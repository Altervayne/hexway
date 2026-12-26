# Third-Party Licenses

Hexway's own source code is licensed under the GNU Affero General Public License
v3.0 or later (see [`LICENSE`](./LICENSE)). Its names and logos are reserved (see
[`NOTICE`](./NOTICE)).

Hexway uses the Rust crates below, at the versions [`Cargo.lock`](./Cargo.lock)
names. All of them allow use in a program under the AGPL-3.0.

## Part of the programs

Microsoft's [Rust for Windows](https://github.com/microsoft/windows-rs) crates,
under MIT or Apache-2.0. Hexway uses them under MIT, whose text follows.

`windows`, `windows-collections`, `windows-core`, `windows-future`,
`windows-link`, `windows-numerics`, `windows-result`, `windows-strings`,
`windows-threading`

```text
MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE
```

## Used only to build them

These run while Hexway is compiled and are not part of its programs.

| Crate | License |
| --- | --- |
| `windows-implement`, `windows-interface` | MIT or Apache-2.0 |
| `proc-macro2`, `quote`, `syn` | MIT or Apache-2.0 |
| `unicode-ident` | (MIT or Apache-2.0) and Unicode-3.0 |
