# Changelog

What each version of `ltr8-bytes` changed. The versions are the project's, the same in every port.

## Unreleased

- Added: the base encodings of RFC 4648, base64, base64url, base32 and base16, read strictly to
  octets and written padded, with a refusal that gives a reason and an index. A parser may limit
  the octets a text holds, with a `max_length` of 16 MiB by default and 128 MiB at most.
  Refs ltr8-io/ltr8-bytes#24
