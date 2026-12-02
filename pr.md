Stores the raw RFC 822 message of each mail, byte for byte, in a new `mails.raw` BLOB column. This is the prerequisite for the headers view, the source/.eml download and the relay. `init_db` adds the column to existing databases at startup; older mails keep an empty `raw`. Extracted fields and the API are unchanged.

Tests cover an SMTP round trip (including a dot-stuffed line and non-UTF-8 bytes) and the migration of a database created without the column.
