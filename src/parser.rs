use std::io::Cursor; // This helps us read byte by byte without losing out place.
use tokio::io::AsyncReadExt;

pub async fn read_line(cursor: &mut Cursor<&[u8]>) -> Result<String, String> {
    let mut line = String::new();
    loop {
        let mut buf = [0; 1];
        if cursor.read(&mut buf).await.map_err(|e| e.to_string())? == 0 {
            return Err("Unexpected EOF".to_string());
        }

        if buf[0] == b'\r' {
            if cursor.read(&mut buf).await.map_err(|e| e.to_string())? == 0 {
                return Err("Unexpected EOF".to_string());
            }
            if buf[0] == b'\n' {
                break;
            } else {
                return Err("Expected \\n after \\r".to_string());
            }
        }

        line.push(buf[0] as char);
    }
    Ok(line)
}

pub async fn parse_resp(buffer: &[u8]) -> Result<Vec<String>, String> {
    let mut cursor = Cursor::new(buffer);
    let mut buf = [0; 1];

    if cursor.read(&mut buf).await.map_err(|e| e.to_string())? == 0 {
        return Err("Empty buffer".to_string());
    }
    if buf[0] != b'*' {
        return Err("Not a RESP array".to_string());
    }

    let len_str = read_line(&mut cursor).await?;
    let num_elements = len_str
        .parse::<usize>()
        .map_err(|_| "Invalid Array length")?;

    let mut result = Vec::new();

    for _ in 0..num_elements {
        if cursor.read(&mut buf).await.map_err(|e| e.to_string())? == 0 {
            return Err("Unexpected EOF".to_string());
        }
        if buf[0] != b'$' {
            return Err("Expected Bulk String '$'".to_string());
        }

        let str_len_str = read_line(&mut cursor).await?;
        let str_len = str_len_str
            .parse::<usize>()
            .map_err(|_| "Invalid string length")?;

        let mut str_buf = vec![0; str_len];
        cursor
            .read_exact(&mut str_buf)
            .await
            .map_err(|e| e.to_string())?;

        result.push(String::from_utf8(str_buf).map_err(|_| "Invalid UTF-8")?);

        // FIX 4: Call .await here
        read_line(&mut cursor).await?;
    }

    Ok(result)
}
