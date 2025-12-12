mod parser;
use parser::parse_resp;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct Database {
    data: HashMap<String, String>,
    expirations: HashMap<String, u64>,
}

type Db = Arc<Mutex<Database>>;

async fn handle_client(mut stream: TcpStream, db: Db) {
    let mut buffer = [0; 512];

    loop {
        match stream.read(&mut buffer).await {
            Ok(0) => break,
            Ok(bytes_read) => {
                let parts = match parse_resp(&buffer[..bytes_read]).await {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("Parse error: {}", e);
                        break;
                    }
                };
                let parts_str: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();

                // 1. Prepare the response variable
                // We will calculate what to send INSIDE the lock, but send it OUTSIDE.
                let response = match parts_str.as_slice() {
                    ["SET", key, value, opt_ex, seconds] if *opt_ex == "EX" => {
                        // Open a scope for the lock
                        let mut db_lock = db.lock().unwrap();

                        if let Ok(secs) = seconds.parse::<u64>() {
                            let start = SystemTime::now();
                            let since_epoch = start.duration_since(UNIX_EPOCH).unwrap();
                            let expiry = since_epoch.as_secs() + secs;

                            db_lock.data.insert(key.to_string(), value.to_string());
                            db_lock.expirations.insert(key.to_string(), expiry);

                            // Return the response string
                            "+OK\r\n".to_string()
                        } else {
                            "-ERR Invalid duration\r\n".to_string()
                        }
                    } // Lock is dropped here automatically!

                    ["SET", key, value] => {
                        let mut db_lock = db.lock().unwrap();
                        db_lock.data.insert(key.to_string(), value.to_string());
                        db_lock.expirations.remove(*key);
                        "+OK\r\n".to_string()
                    }

                    ["GET", key] => {
                        let mut db_lock = db.lock().unwrap();
                        let current_time = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap()
                            .as_secs();

                        let is_expired = if let Some(expiry) = db_lock.expirations.get(*key) {
                            current_time > *expiry
                        } else {
                            false
                        };

                        if is_expired {
                            db_lock.data.remove(*key);
                            db_lock.expirations.remove(*key);
                            "$-1\r\n".to_string()
                        } else {
                            match db_lock.data.get(*key) {
                                // We must CLONE the value or format! it to a new String
                                // because we can't hold a reference to 'db_lock' after we drop it.
                                Some(value) => format!("${}\r\n{}\r\n", value.len(), value),
                                None => "$-1\r\n".to_string(),
                            }
                        }
                    }

                    _ => "-ERR Unknown command\r\n".to_string(),
                };

                // 2. Write the response
                // The lock is GONE now. It is safe to await.
                if let Err(e) = stream.write_all(response.as_bytes()).await {
                    eprintln!("Failed to write to stream: {}", e);
                    break;
                }
            }
            Err(e) => {
                eprintln!("Failed to read from stream: {}", e);
                break;
            }
        }
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // bind the listener to some port
    let listener = TcpListener::bind("127.0.0.1:6379").await?;
    println!("Mini-redis running on server 127.0.0.1:6379");

    let db = Arc::new(Mutex::new(Database {
        data: HashMap::new(),
        expirations: HashMap::new(),
    }));

    loop {
        let (stream, _) = listener.accept().await?;
        let db_handle = db.clone();
        println!("New client connected!");

        tokio::spawn(async move {
            handle_client(stream, db_handle).await;
        });
    }
}
