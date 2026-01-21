// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use photos_lib::metadata::extract_metadata;

fn main() {
    let path = Path::new("/Users/abhi/Desktop/IMG_1561.jpeg");
    match extract_metadata(path) {
        Ok(meta) => {
            println!("Date: {:?}", meta.date);
            println!("Location: {:?}", meta.location);
        }
        Err(e) => println!("Error: {}", e),
    }

    photos_lib::run()
}



