# Manual: Kokoro model and voice download

Use a temporary app-data root so the check does not touch real data.

```sh
export LISTENTOMYHOMEWORK_DATA_DIR=/tmp/ltmh-manual-download
rm -rf "$LISTENTOMYHOMEWORK_DATA_DIR"
cargo run
```

1. Confirm the **Kokoro model and voices** window opens on launch.
2. Confirm it shows a download size of 329.9 MB, the Apache-2.0 license link,
   and the sentence "Nothing downloads until you choose Download.".
3. Leave the window open for 10 seconds. Confirm `models/` stays empty.
4. Click **Download**. Confirm the progress bar and byte count advance.
5. After at least 10% progress, close the app. Confirm
   `models/kokoro/model.onnx.part` is non-empty.
6. Relaunch. Confirm the window opens and the progress starts from the existing
   `.part` size rather than zero. Let it finish.
7. Confirm these files exist and `models/assets.sha256` verifies:

   ```sh
   (cd "$LISTENTOMYHOMEWORK_DATA_DIR/models" && sha256sum -c assets.sha256)
   ```

8. Reopen the window from **Menu → Settings**. Confirm it reports the assets
   are ready.
9. With the network disconnected, delete `models/` and relaunch. Click
   **Download**. Confirm an error is displayed, no final asset file exists, and
   the app stays usable.
