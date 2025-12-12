# Mini-Redis
This is a minimal redis server written in the rust language.

## Usage

```bash
$ cargo run
```

This runs a database server at 127.0.0.1:6379

now to access it using the redis cli tool:

```bash
$ redis-cli -p 6379
```

These are the available commands:
insert a key value pair:
```bash
$ SET <key> <value>
```
insert a key value pair with an expiration time:
```bash
$ SET <key> <value> EX <seconds>
```

get the value of a key:
```bash
$ GET <key>
```

that's it for this version.
