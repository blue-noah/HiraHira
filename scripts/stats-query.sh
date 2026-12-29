#!/usr/bin/env zsh
# Reads HiraHira's anonymous play statistics (ADR 0034) from Workers Analytics Engine, with its SQL
# API. The dataset is hirahira_plays; web/cloudflare/functions/api/stats.js writes, for every game:
#   index1  platform: web, desktop, amiga-web or msx-web
#   blob1 platform, blob2 version, blob3 score band, blob4 fps band, blob5 GPU vendor,
#   blob6 GPU architecture, blob7 screen band, blob8 browser, blob9 system
#   double1 minutes, double2 seasons, double3 browser major, double4 system major, double5 schema,
#   double6 1 if the minutes are of a visit already counted (the Amiga's and MSX's pages, issue #243):
#   the games are the rows without it, the minutes are those of all
# and, in hirahira_openings, for every time the game's page opens (ADR 0043):
#   index1 and blob1 WebGPU (ok, missing, no-adapter, failed), blob2 screen size, blob3 browser,
#   blob4 system, blob5 language; double1 browser major, double2 system major, double3 schema,
#   double4 pixel ratio
# Rows are kept for three months. At high volume Analytics Engine samples them: every count below
# is weighted by _sample_interval.
#
# Usage: CLOUDFLARE_API_TOKEN=… CLOUDFLARE_ACCOUNT_ID=… scripts/stats-query.sh [days|minutes|gpus|platforms|openings|screens|languages|'<SQL without FORMAT>']
# The token needs only Account › Account Analytics › Read. It is read from the environment and
# handed to curl on its standard input, never on the command line; this script never prints it.
set -euo pipefail

: ${CLOUDFLARE_API_TOKEN:?an API token with Account Analytics Read, in the environment}
: ${CLOUDFLARE_ACCOUNT_ID:?the Cloudflare account ID, in the environment}
recent="timestamp > NOW() - INTERVAL '30' DAY"
first="double6 = 0"

case ${1:-days} in
  # Games per day and platform, over the last 30 days.
  days) sql="SELECT toStartOfInterval(timestamp, INTERVAL '1' DAY) AS day, blob1 AS platform, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent AND $first GROUP BY day, platform ORDER BY day, platform" ;;
  # The minutes played, the games and the mean game, per platform.
  minutes) sql="SELECT blob1 AS platform, SUM(_sample_interval * double1) AS minutes, SUM(IF($first, _sample_interval, 0)) AS games, SUM(_sample_interval * double1) / SUM(IF($first, _sample_interval, 0)) AS mean_minutes FROM hirahira_plays WHERE $recent GROUP BY platform ORDER BY games DESC" ;;
  # GPU vendors and architectures.
  gpus) sql="SELECT blob5 AS vendor, blob6 AS architecture, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent AND $first GROUP BY vendor, architecture ORDER BY games DESC LIMIT 50" ;;
  # Platforms, browsers and systems.
  platforms) sql="SELECT blob1 AS platform, blob8 AS browser, blob9 AS os, SUM(_sample_interval) AS games FROM hirahira_plays WHERE $recent AND $first GROUP BY platform, browser, os ORDER BY games DESC LIMIT 50" ;;
  # The browsers that opened the game's page, and whether they have the WebGPU it needs.
  openings) sql="SELECT blob1 AS webgpu, blob3 AS browser, double1 AS browser_major, blob4 AS os, double2 AS os_major, SUM(_sample_interval) AS openings FROM hirahira_openings WHERE $recent GROUP BY webgpu, browser, browser_major, os, os_major ORDER BY openings DESC LIMIT 50" ;;
  # The screens and the languages of those browsers.
  screens) sql="SELECT blob2 AS screen, double4 AS pixel_ratio, blob4 AS os, SUM(_sample_interval) AS openings FROM hirahira_openings WHERE $recent GROUP BY screen, pixel_ratio, os ORDER BY openings DESC LIMIT 50" ;;
  languages) sql="SELECT blob5 AS language, SUM(_sample_interval) AS openings FROM hirahira_openings WHERE $recent GROUP BY language ORDER BY openings DESC LIMIT 50" ;;
  *) sql=$1 ;;
esac

print -r -- "Authorization: Bearer $CLOUDFLARE_API_TOKEN" |
  curl -sS --fail-with-body --max-time 30 --header @- --data-binary "$sql FORMAT TabSeparated" \
    "https://api.cloudflare.com/client/v4/accounts/$CLOUDFLARE_ACCOUNT_ID/analytics_engine/sql"
