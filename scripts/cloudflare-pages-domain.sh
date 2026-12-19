#!/usr/bin/env bash
# Attaches a custom domain to a Cloudflare Pages project, and points the domain's DNS name at the
# project with a proxied CNAME, when the zone is in the same account (plan docs/plans/site.md,
# section 5). Run by the deploy workflow after every deploy: it changes only what is missing, so it
# does its work once and then only reports the domain's status.
#
# It never fails the deploy. When the token lacks a permission (Pages edit for the domain, zone
# read and DNS edit for the record) or the zone is elsewhere, it emits a ::warning:: that says what
# to do by hand in the Cloudflare dashboard. It never prints the token. Bash, not zsh: the deploy
# runner has no zsh.
#
# Usage: CLOUDFLARE_API_TOKEN=... CLOUDFLARE_ACCOUNT_ID=... scripts/cloudflare-pages-domain.sh <project> <domain>
set -uo pipefail

project=${1:?the Pages project}
domain=${2:?the custom domain}
api=${CLOUDFLARE_API:-https://api.cloudflare.com/client/v4}
manual="by hand, once: Cloudflare dashboard, Workers & Pages, $project, Custom domains, Set up a custom domain, $domain"
record="add a proxied CNAME record from $domain to $project.pages.dev, once, in the DNS of the domain's zone (Cloudflare dashboard, the zone, DNS, Records), or give the token Zone Read and DNS Edit on that zone"

# A call to the API; the answer, or an empty object if the network failed.
call() {
  curl -sS --max-time 30 -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" -H "Content-Type: application/json" "$@" \
    || echo '{}'
}

# The API's own words about why a call failed.
reason() {
  jq -r '[.errors[]? | "\(.code): \(.message)"] | join("; ") | if . == "" then "no answer" else . end' <<<"$1"
}

ok() {
  jq -e '.success == true' <<<"$1" > /dev/null 2>&1
}

# 1. The domain on the Pages project.
domains=$(call "$api/accounts/$CLOUDFLARE_ACCOUNT_ID/pages/projects/$project/domains")
if ! ok "$domains"; then
  echo "::warning::Cannot read the custom domains of the Pages project $project ($(reason "$domains")). Attach $domain $manual"
  exit 0
fi
status=$(jq -r --arg name "$domain" '.result[]? | select(.name == $name) | .status' <<<"$domains")
if [ -z "$status" ]; then
  added=$(call -X POST "$api/accounts/$CLOUDFLARE_ACCOUNT_ID/pages/projects/$project/domains" \
    --data "$(jq -n --arg name "$domain" '{name: $name}')")
  if ! ok "$added"; then
    echo "::warning::Cannot attach $domain to the Pages project $project ($(reason "$added")). Attach it $manual"
    exit 0
  fi
  status=$(jq -r '.result.status' <<<"$added")
  echo "Attached $domain to the Pages project $project"
fi
echo "The custom domain $domain of $project is $status"

# 2. The CNAME, in the zone of the account that holds the domain: the longest suffix of the name
# that is a zone.
zone=""
name=$domain
while [[ $name == *.* ]]; do
  zones=$(call "$api/zones?name=$name&account.id=$CLOUDFLARE_ACCOUNT_ID")
  if ! ok "$zones"; then
    echo "::warning::Cannot look up the zone of $domain ($(reason "$zones")): $record."
    exit 0
  fi
  zone=$(jq -r '.result[0].id // empty' <<<"$zones")
  [ -n "$zone" ] && break
  name=${name#*.}
done
if [ -z "$zone" ]; then
  echo "::warning::No zone of this Cloudflare account holds $domain: add a CNAME record from $domain to $project.pages.dev where its DNS is."
  exit 0
fi

records=$(call "$api/zones/$zone/dns_records?name=$domain")
if ! ok "$records"; then
  echo "::warning::Cannot read the DNS records of $domain in the zone $name ($(reason "$records")): $record."
  exit 0
fi
existing=$(jq -r '.result[0] | select(. != null) | "\(.type) \(.content)"' <<<"$records")
if [ -n "$existing" ]; then
  echo "DNS: $domain is $existing"
  exit 0
fi
created=$(call -X POST "$api/zones/$zone/dns_records" \
  --data "$(jq -n --arg name "$domain" --arg target "$project.pages.dev" \
    '{type: "CNAME", name: $name, content: $target, proxied: true, ttl: 1, comment: "Cloudflare Pages, by the deploy workflow"}')")
if ! ok "$created"; then
  echo "::warning::Cannot add the DNS record of $domain in the zone $name ($(reason "$created")): $record."
  exit 0
fi
echo "DNS: added a proxied CNAME from $domain to $project.pages.dev"
