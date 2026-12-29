S=/private/tmp/claude-501/s/598776418901/scratchpad; cd $S/m/strumline
cargo test --release --no-fail-fast 2>&1 | grep -E "FAILED|panicked|^error|glows|result: F" -A1
cargo build --release --bins --examples 2>&1 | grep -E "^error|Finished"
target/release/examples/flicker "$S/songs/test song.timing.json" "$S/songs/Hum Tum - U-n-I-0m00-3m00.timing.json" | sed 's/x Some.*//;s/x None.*//'
cd $S/songs; rm -f *0m40-1m20*
one(){ $S/m/strumline/target/release/strumline "$1" --from 0:40 --to 1:20 --visual $2 2>&1 | tr '\r' '\n' | grep -iE "error"
 f=(*0m40-1m20-$2.mp4); ffmpeg -nostdin -v error -y -i "$f[1]" -c:v libx264 -preset fast -crf 20 -maxrate 5M -bufsize 10M -c:a aac -b:a 160k -movflags +faststart "$S/send/$3 - glow.mp4"
 ffmpeg -nostdin -v error -y -ss 20 -i "$f[1]" -vf "fps=15,scale=216:-1,tile=8x1" -frames:v 1 $S/sheet-$2.png; ls -la "$S/send/$3 - glow.mp4" | awk '{print $5}'; }
one "Running Through The Night.mp3" ring "Sound ring"
one "Running Through The Night.mp3" unfurl "Unfurl"
one "Hum Tum - U-n-I.mp3" curl "The curl"
one "Mohombi - Say Jambo.mp3" fern "The fern"
one "Running Through The Night.mp3" circles "Circles"
one "Mohombi - Say Jambo.mp3" one-line "One line"
cd $S; ffmpeg -v error -y -i sheet-ring.png -i sheet-unfurl.png -i sheet-curl.png -filter_complex vstack=3 sheetA.png; ffmpeg -v error -y -i sheet-fern.png -i sheet-circles.png -i sheet-one-line.png -filter_complex vstack=3 sheetB.png
