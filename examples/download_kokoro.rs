//! Downloads the pinned Kokoro model and voice assets into the app data
//! directory. Used by the manual synthesis smoke check.

use std::error::Error;

use listentomyhomework::app_data::AppData;
use listentomyhomework::model_assets::ModelStore;

fn main() -> Result<(), Box<dyn Error>> {
    let data = AppData::resolve().ok_or("cannot resolve the app data directory")?;
    data.ensure()?;

    let store = ModelStore::from_app_data(&data);
    if store.present() {
        println!("assets already present in {}", store.root().display());
    } else {
        println!("downloading assets into {}", store.root().display());
        store.download_all()?;
        println!("assets verified and ready");
    }

    Ok(())
}
