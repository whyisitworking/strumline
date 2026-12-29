S=/private/tmp/claude-501/s/639527542533/scratchpad
cargo build --release 2>&1 | tail -1; cp target/release/strumline $S/strumline-now; cd ../listening
one(){ # song, options, visual, short name
  /usr/bin/time -p $S/strumline-now "$1" ${=2} --visual $3 2>&1 | tr '\r' '\n' | grep -E "^Video|rror|real"
  local f=("${1%.mp3}"*"-$3.mp4"); local out="phone/$4 - $5.mp4"
  for p in 1 2; do ffmpeg -nostdin -v error -y -i "$f[1]" -c:v libx264 -preset fast -b:v 1080k -maxrate 3M -bufsize 6M -aq-mode 3 -pass $p -passlogfile "$S/pass-$3-$5" $([ $p = 1 ] && echo "-an -f null" || echo "-c:a aac -b:a 128k -movflags +faststart -f mp4") "$([ $p = 1 ] && echo /dev/null || echo "$out")"; done
  python3 $S/flash.py "$f[1]"; }
setopt extendedglob shwordsplit
one "test song.mp3" "" unfurl "Unfurl" "test song"
one "Running Through The Night.mp3" "--to 3:00" unfurl "Unfurl" "Running Through The Night"
one "test song.mp3" "" curl "The curl" "test song"
one "Hum Tum - U-n-I.mp3" "--to 3:00" curl "The curl" "Hum Tum"
one "test song.mp3" "" fern "The fern" "test song"
one "Mohombi - Say Jambo.mp3" "--to 3:00" fern "The fern" "Say Jambo"
one "test song.mp3" "" circles "Circles" "test song"
one "Running Through The Night.mp3" "--to 3:00" circles "Circles" "Running Through The Night"
ls -la *.mp4 phone
