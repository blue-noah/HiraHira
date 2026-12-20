#!/usr/bin/env zsh
# Reads HiraHira's anonymous play statistics (ADR 0034) from Workers Analytics Engine, with its SQL
# API. The dataset is hirahira_plays; web/cloudflare/functions/api/stats.js writes, for every game:
#   index1  platform
#   blob1 platform, blob2 version, blob3 score band, blob4 fps band, blob5 GPU vendor,
#   blob6 GPU architecture, blob7 screen band, blob8 browser, blob9 system
#   double1 minutes, double2 seasons, double3 browser major, double4 system major, double5 schema
# Rows are kept for three months. At high volume Analytics Engine samples them: every count below
# is weighted by _sample_interval.
#
# Usage: CLOUDFLARE_API_TOKEN=… CLOUDFLARE_ACCOUNT_ID=… scripts/stats-query.sh [days|minutes|gpus|platforms|'<SQL without FORMAT>']
# The token needs only Account › Account Analytics › Read. It is read from the environment and
# handed to curl on its standard input, never on the command line; this script never prints it.
set -euo pipefail

: ${CLOUDFLARE_API_TOKEN:?an API token with Account Analytics Read, in the environment}
: ${CLOUDFLARE_ACCOUNT_ID:?the Cloudflare account ID, in the environment}
recent="timestamp > NOW() - INTERVAL '30' DAY"

case ${1:-days} in
  # Games per day and platform, over the last 30 days.
  days) sql="SELECT toStartOfInterval(timestamp, INTERVAL '1' DAY) AS day, blob1 AS platform, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent GROUP BY day, platform ORDER BY day, platform" ;;
  # The median and the mean game, in minutes, per platform.
  minutes) sql="SELECT blob1 AS platform, quantileExactWeighted(0.5)(double1, _sample_interval) AS median_minutes, SUM(_sample_interval * double1) / SUM(_sample_interval) AS mean_minutes, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent GROUP BY platform ORDER BY games DESC" ;;
  # GPU vendors and architectures.
  gpus) sql="SELECT blob5 AS vendor, blob6 AS architecture, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent GROUP BY vendor, architecture ORDER BY games DESC LIMIT 50" ;;
  # Platforms, browsers and systems.
  platforms) sql="SELECT blob1 AS platform, blob8 AS browser, blob9 AS os, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent GROUP BY platform, browser, os ORDER BY games DESC LIMIT 50" ;;
  *) sql=$1 ;;
esac

print -r -- "Authorization: Bearer $CLOUDFLARE_API_TOKEN" |
  curl -sS --fail-with-body --max-time 30 --header @- --data-binary "$sql FORMAT TabSeparated" \
    "https://api.cloudflare.com/client/v4/accounts/$CLOUDFLARE_ACCOUNT_ID/analytics_engine/sql"
