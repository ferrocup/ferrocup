# Benchmarks

How fast Ferrocup's stages are, and how much memory each uses, as measured on the day that a section
names. [The design document for the benchmarks](design/benchmarks.md) says what each benchmark
measures, how the runs are made and when a number may be believed.

- **A section is never edited afterwards.** A new run gets a section of its own, above the others.
- **Times compare only inside one section,** or where the machine and the compiler are the same. A
  number from here says nothing about another machine.
- **Only the corpus shows Ferrocup's speed on real code.** The other inputs are made up, and each is
  read against its own earlier number.

## 2026-12-27: lexing, parsing, lines and documentation comments

- **Commit:** `234b0d8b`, with no changed files
- **Machine:** a MacBook Pro with an Apple M1 Pro and 32 GB of memory, on mains power, with macOS
  27.2.1. A desktop's usual programs were open, and nothing else heavy ran.
- **Compiler:** Rust 1.101.0, for `aarch64-apple-darwin`, with the release profile
- **Corpus:** Apache Commons Lang, as the committed list pins it
- **Runs:** the commit compared with itself, so ten runs of each benchmark. The time is the middle
  one of the ten. The noise is how much longer the slowest of the ten took than the fastest.

In the comparison, no benchmark was seen as faster or slower. The two sides of `parse` on the corpus
were 1.7 % apart, though both were the same build.

| Benchmark                   | Bytes read |      Time |  Noise |    Speed | Allocations | Bytes allocated | Most bytes live |
| --------------------------- | ---------: | --------: | -----: | -------: | ----------: | --------------: | --------------: |
| `lex/members-256k`          |    263,098 |   2.46 ms |  2.9 % | 107 MB/s |          16 |       3,145,680 |       1,572,864 |
| `lex/members-1m`            |  1,049,494 |  10.07 ms |  2.9 % | 104 MB/s |          18 |      12,582,864 |       6,291,456 |
| `lex/modern-256k`           |    262,436 |   2.32 ms |  3.3 % | 113 MB/s |          16 |       3,145,680 |       1,572,864 |
| `lex/modern-1m`             |  1,049,522 |   9.54 ms |  3.4 % | 110 MB/s |          18 |      12,582,864 |       6,291,456 |
| `lex/comments-256k`         |    263,284 |  505.6 µs |  2.9 % | 521 MB/s |          13 |         393,168 |         196,608 |
| `lex/comments-1m`           |  1,048,744 |   2.01 ms |  2.8 % | 523 MB/s |          15 |       1,572,816 |         786,432 |
| `lex/markdown-256k`         |    263,562 |  718.3 µs |  3.3 % | 367 MB/s |          14 |         786,384 |         393,216 |
| `lex/markdown-1m`           |  1,049,704 |   2.87 ms |  2.8 % | 366 MB/s |          16 |       3,145,680 |       1,572,864 |
| `lex/literals-256k`         |    262,551 |   2.32 ms |  3.3 % | 113 MB/s |          16 |       3,145,680 |       1,572,864 |
| `lex/literals-1m`           |  1,049,435 |   9.48 ms |  3.9 % | 111 MB/s |          18 |      12,582,864 |       6,291,456 |
| `lex/escapes-256k`          |    262,792 |   2.11 ms |  6.4 % | 124 MB/s |       6,117 |       1,769,944 |         786,576 |
| `lex/escapes-1m`            |  1,052,336 |   8.45 ms |  3.4 % | 125 MB/s |      24,425 |       7,081,088 |       3,145,872 |
| `lex/non-ascii-256k`        |    262,186 |   3.19 ms |  3.3 % |  82 MB/s |       7,659 |       1,645,813 |         786,455 |
| `lex/non-ascii-1m`          |  1,049,466 |  12.89 ms |  3.2 % |  81 MB/s |      30,565 |       6,584,811 |       3,145,752 |
| `lex/lookahead-256k`        |    263,050 |   4.01 ms |  2.9 % |  66 MB/s |          17 |       6,291,408 |       3,145,728 |
| `lex/lookahead-1m`          |  1,049,606 |  16.46 ms |  2.1 % |  64 MB/s |          19 |      25,165,776 |      12,582,912 |
| `lex/nested-256k`           |    270,900 |   3.74 ms |  2.5 % |  72 MB/s |          17 |       6,291,408 |       3,145,728 |
| `lex/nested-1m`             |  1,056,648 |  15.31 ms |  2.5 % |  69 MB/s |          19 |      25,165,776 |      12,582,912 |
| `lex/chain-256k`            |    320,224 |   5.31 ms |  3.3 % |  60 MB/s |          18 |      12,582,864 |       6,291,456 |
| `lex/chain-1m`              |  1,120,788 |  18.47 ms |  2.9 % |  61 MB/s |          20 |      50,331,600 |      25,165,824 |
| `lex/broken-256k`           |    261,427 |   2.42 ms |  3.8 % | 108 MB/s |          16 |       3,145,680 |       1,572,864 |
| `lex/broken-1m`             |  1,042,943 |  10.03 ms |  3.6 % | 104 MB/s |          18 |      12,582,864 |       6,291,456 |
| `lex/corpus-commons-lang`   |  8,938,031 |  49.06 ms |  2.8 % | 182 MB/s |       5,697 |      54,919,008 |       1,572,864 |
| `parse/members-256k`        |    263,098 |   6.08 ms |  5.2 % |  43 MB/s |       2,805 |      22,319,670 |       9,985,843 |
| `parse/members-1m`          |  1,049,494 |  25.07 ms |  5.6 % |  42 MB/s |      10,909 |      89,200,614 |      39,897,235 |
| `parse/modern-256k`         |    262,436 |   5.76 ms |  5.2 % |  46 MB/s |       2,443 |      21,921,978 |       9,853,610 |
| `parse/modern-1m`           |  1,049,522 |  23.49 ms |  6.1 % |  45 MB/s |       9,459 |      87,554,520 |      39,333,284 |
| `parse/comments-256k`       |    263,284 |  754.3 µs |  3.0 % | 349 MB/s |         196 |       1,823,329 |         891,747 |
| `parse/comments-1m`         |  1,048,744 |   2.98 ms |  2.9 % | 352 MB/s |         596 |       7,283,563 |       3,559,779 |
| `parse/markdown-256k`       |    263,562 |   1.09 ms |  4.1 % | 242 MB/s |         391 |       2,605,286 |       1,385,281 |
| `parse/markdown-1m`         |  1,049,704 |   4.30 ms |  6.0 % | 244 MB/s |       1,365 |      10,400,816 |       5,526,049 |
| `parse/literals-256k`       |    262,551 |   6.54 ms |  4.3 % |  40 MB/s |      17,275 |      13,629,256 |       6,376,442 |
| `parse/literals-1m`         |  1,049,435 |  27.62 ms |  4.0 % |  38 MB/s |      68,835 |      54,505,912 |      25,498,394 |
| `parse/escapes-256k`        |    262,792 |   3.91 ms |  4.3 % |  67 MB/s |      13,312 |       7,966,354 |       3,215,030 |
| `parse/escapes-1m`          |  1,052,336 |  16.08 ms |  4.7 % |  65 MB/s |      53,012 |      31,865,710 |      12,859,694 |
| `parse/non-ascii-256k`      |    262,186 |   5.85 ms |  2.1 % |  45 MB/s |      16,450 |      11,797,701 |       5,334,709 |
| `parse/non-ascii-1m`        |  1,049,466 |  24.24 ms |  4.5 % |  43 MB/s |      65,538 |      47,184,378 |      21,332,438 |
| `parse/lookahead-256k`      |    263,050 |  11.77 ms |  3.9 % |  22 MB/s |       3,332 |      44,980,744 |      19,850,468 |
| `parse/lookahead-1m`        |  1,049,606 |  48.88 ms |  3.9 % |  21 MB/s |      13,026 |     179,836,446 |      79,354,436 |
| `parse/nested-256k`         |    270,900 |  16.26 ms |  3.5 % |  17 MB/s |         197 |      48,474,688 |      21,491,109 |
| `parse/nested-1m`           |  1,056,648 |  65.58 ms |  2.6 % |  16 MB/s |         466 |     192,671,005 |      85,364,326 |
| `parse/chain-256k`          |    320,224 |  15.86 ms |  5.0 % |  20 MB/s |          82 |      57,093,354 |      26,557,246 |
| `parse/chain-1m`            |  1,120,788 |  55.96 ms |  2.9 % |  20 MB/s |         100 |     222,371,022 |     102,387,311 |
| `parse/broken-256k`         |    261,427 |   6.12 ms |  5.3 % |  43 MB/s |       2,574 |      22,259,078 |       9,993,448 |
| `parse/broken-1m`           |  1,042,943 |  24.64 ms |  3.6 % |  42 MB/s |      10,000 |      88,977,176 |      39,929,336 |
| `parse/corpus-commons-lang` |  8,938,031 | 125.50 ms |  3.8 % |  71 MB/s |      76,230 |     356,218,109 |      10,234,907 |
| `lines/members-256k`        |    263,098 |  293.0 µs |  5.2 % | 898 MB/s |          13 |          65,524 |          32,768 |
| `lines/members-1m`          |  1,049,494 |   1.17 ms |  4.9 % | 898 MB/s |          15 |         262,132 |         131,072 |
| `lines/comments-256k`       |    263,284 |  290.8 µs |  2.3 % | 905 MB/s |          13 |          65,524 |          32,768 |
| `lines/comments-1m`         |  1,048,744 |   1.15 ms |  2.7 % | 910 MB/s |          15 |         262,132 |         131,072 |
| `lines/non-ascii-256k`      |    262,186 |  282.1 µs |  2.4 % | 929 MB/s |          13 |          65,524 |          32,768 |
| `lines/non-ascii-1m`        |  1,049,466 |   1.13 ms |  3.0 % | 932 MB/s |          15 |         262,132 |         131,072 |
| `lines/corpus-commons-lang` |  8,938,031 |   9.95 ms |  1.8 % | 898 MB/s |       4,867 |       2,487,064 |          65,536 |
| `doc/comments-256k`         |    154,926 |   3.20 ms |  3.4 % |  48 MB/s |      27,077 |      29,447,036 |          58,700 |
| `doc/comments-1m`           |    617,466 |  12.69 ms |  4.8 % |  49 MB/s |     107,807 |     117,179,876 |          58,700 |
| `doc/markdown-256k`         |    241,478 |   8.75 ms |  4.4 % |  28 MB/s |     102,122 |      51,714,576 |          58,320 |
| `doc/markdown-1m`           |    961,586 |  34.58 ms |  4.7 % |  28 MB/s |     406,264 |     207,141,742 |          58,320 |
| `doc/corpus-commons-lang`   |  2,654,097 |  50.66 ms |  4.4 % |  52 MB/s |     312,259 |     469,263,641 |       2,159,980 |
| `parse/empty`               |          0 |    0.3 µs |  6.4 % |          |          10 |             330 |             254 |
| `thread/empty`              |          0 |   31.5 µs | 16.0 % |          |          13 |             450 |             350 |

What each input holds:

| Benchmark                   | Counts                                                                                             |
| --------------------------- | -------------------------------------------------------------------------------------------------- |
| `lex/members-256k`          | 88,375 tokens, 0 errors                                                                            |
| `lex/members-1m`            | 351,643 tokens, 0 errors                                                                           |
| `lex/modern-256k`           | 82,881 tokens, 0 errors                                                                            |
| `lex/modern-1m`             | 328,161 tokens, 0 errors                                                                           |
| `lex/comments-256k`         | 12,577 tokens, 0 errors                                                                            |
| `lex/comments-1m`           | 50,017 tokens, 0 errors                                                                            |
| `lex/markdown-256k`         | 24,949 tokens, 0 errors                                                                            |
| `lex/markdown-1m`           | 99,177 tokens, 0 errors                                                                            |
| `lex/literals-256k`         | 69,072 tokens, 0 errors                                                                            |
| `lex/literals-1m`           | 275,996 tokens, 0 errors                                                                           |
| `lex/escapes-256k`          | 33,373 tokens, 0 errors                                                                            |
| `lex/escapes-1m`            | 133,489 tokens, 0 errors                                                                           |
| `lex/non-ascii-256k`        | 58,423 tokens, 0 errors                                                                            |
| `lex/non-ascii-1m`          | 233,475 tokens, 0 errors                                                                           |
| `lex/lookahead-256k`        | 171,721 tokens, 0 errors                                                                           |
| `lex/lookahead-1m`          | 684,973 tokens, 0 errors                                                                           |
| `lex/nested-256k`           | 239,761 tokens, 0 errors                                                                           |
| `lex/nested-1m`             | 935,065 tokens, 0 errors                                                                           |
| `lex/chain-256k`            | 320,117 tokens, 0 errors                                                                           |
| `lex/chain-1m`              | 1,120,407 tokens, 0 errors                                                                         |
| `lex/broken-256k`           | 87,629 tokens, 0 errors                                                                            |
| `lex/broken-1m`             | 348,691 tokens, 0 errors                                                                           |
| `lex/corpus-commons-lang`   | 1,581,120 tokens, 0 errors                                                                         |
| `parse/members-256k`        | 88,375 tokens, 43,759 nodes, 0 errors, 0 files-with-errors, 657,542 looks                          |
| `parse/members-1m`          | 351,643 tokens, 174,115 nodes, 0 errors, 0 files-with-errors, 2,616,290 looks                      |
| `parse/modern-256k`         | 82,881 tokens, 40,701 nodes, 0 errors, 0 files-with-errors, 672,975 looks                          |
| `parse/modern-1m`           | 328,161 tokens, 161,151 nodes, 0 errors, 0 files-with-errors, 2,664,561 looks                      |
| `parse/comments-256k`       | 12,577 tokens, 3,014 nodes, 0 errors, 0 files-with-errors, 44,813 looks                            |
| `parse/comments-1m`         | 50,017 tokens, 11,984 nodes, 0 errors, 0 files-with-errors, 178,193 looks                          |
| `parse/markdown-256k`       | 24,949 tokens, 3,889 nodes, 0 errors, 0 files-with-errors, 54,119 looks                            |
| `parse/markdown-1m`         | 99,177 tokens, 15,457 nodes, 0 errors, 0 files-with-errors, 215,107 looks                          |
| `parse/literals-256k`       | 69,072 tokens, 28,681 nodes, 0 errors, 0 files-with-errors, 676,142 looks                          |
| `parse/literals-1m`         | 275,996 tokens, 114,601 nodes, 0 errors, 0 files-with-errors, 2,701,706 looks                      |
| `parse/escapes-256k`        | 33,373 tokens, 16,525 nodes, 0 errors, 0 files-with-errors, 248,320 looks                          |
| `parse/escapes-1m`          | 133,489 tokens, 66,097 nodes, 0 errors, 0 files-with-errors, 993,196 looks                         |
| `parse/non-ascii-256k`      | 58,423 tokens, 25,936 nodes, 0 errors, 0 files-with-errors, 463,019 looks                          |
| `parse/non-ascii-1m`        | 233,475 tokens, 103,646 nodes, 0 errors, 0 files-with-errors, 1,850,347 looks                      |
| `parse/lookahead-256k`      | 171,721 tokens, 91,261 nodes, 0 errors, 0 files-with-errors, 1,670,231 looks                       |
| `parse/lookahead-1m`        | 684,973 tokens, 364,027 nodes, 0 errors, 0 files-with-errors, 6,662,333 looks                      |
| `parse/nested-256k`         | 239,761 tokens, 119,701 nodes, 0 errors, 0 files-with-errors, 2,452,601 looks                      |
| `parse/nested-1m`           | 935,065 tokens, 466,831 nodes, 0 errors, 0 files-with-errors, 9,565,112 looks                      |
| `parse/chain-256k`          | 320,117 tokens, 120,053 nodes, 0 errors, 0 files-with-errors, 1,920,935 looks                      |
| `parse/chain-1m`            | 1,120,407 tokens, 420,183 nodes, 0 errors, 0 files-with-errors, 6,723,245 looks                    |
| `parse/broken-256k`         | 87,629 tokens, 40,372 nodes, 587 errors, 1 files-with-errors, 634,596 looks                        |
| `parse/broken-1m`           | 348,691 tokens, 161,246 nodes, 2,355 errors, 1 files-with-errors, 2,486,178 looks                  |
| `parse/corpus-commons-lang` | 1,581,120 tokens, 792,729 nodes, 0 errors, 0 files-with-errors, 14,530,294 looks                   |
| `lines/members-256k`        | 7,008 lines                                                                                        |
| `lines/members-1m`          | 27,882 lines                                                                                       |
| `lines/comments-256k`       | 7,075 lines                                                                                        |
| `lines/comments-1m`         | 28,135 lines                                                                                       |
| `lines/non-ascii-256k`      | 4,915 lines                                                                                        |
| `lines/non-ascii-1m`        | 19,639 lines                                                                                       |
| `lines/corpus-commons-lang` | 213,930 lines                                                                                      |
| `doc/comments-256k`         | 393 traditional, 262 markdown, 154,926 comment-bytes, 51,090 pieces, 6,681 nodes, 0 problems       |
| `doc/comments-1m`           | 1,563 traditional, 1,042 markdown, 617,466 comment-bytes, 203,190 pieces, 26,571 nodes, 0 problems |
| `doc/markdown-256k`         | 0 traditional, 648 markdown, 241,478 comment-bytes, 99,468 pieces, 14,094 nodes, 0 problems        |
| `doc/markdown-1m`           | 0 traditional, 2,576 markdown, 961,586 comment-bytes, 395,416 pieces, 56,028 nodes, 0 problems     |
| `doc/corpus-commons-lang`   | 7,030 traditional, 0 markdown, 2,654,097 comment-bytes, 821,124 pieces, 78,496 nodes, 12 problems  |
| `parse/empty`               | 1 tokens, 1 nodes, 0 errors, 0 files-with-errors, 5 looks                                          |
| `thread/empty`              | 1 tokens, 1 nodes, 0 errors, 0 files-with-errors, 5 looks                                          |

## 2026-12-27: what the first numbers decide

On the same machine, with the same compiler and at the same sitting. Each question was measured as a
comparison of the commit `234b0d8b` with a copy of it that differs in one thing, five runs a side,
once in each order. No copy was merged. Each cell has the time of the commit, the time of the copy,
the ratio of the two and the verdict.

### The count of looks costs about 5 % of parsing

The copy does not count how often the parser looks at a token.

| Benchmark                   | The copy second in each turn                    | The copy first                        |
| --------------------------- | ----------------------------------------------- | ------------------------------------- |
| `parse/members-1m`          | 25.42 ms to 23.86 ms, 0.939, no difference seen | 25.18 ms to 24.16 ms, 0.959, faster   |
| `parse/lookahead-1m`        | 49.03 ms to 46.38 ms, 0.946, faster             | 49.64 ms to 45.60 ms, 0.919, faster   |
| `parse/corpus-commons-lang` | 126.58 ms to 119.82 ms, 0.947, faster           | 126.91 ms to 121.21 ms, 0.955, faster |

With the count, `parse` on the corpus took 5.6 % and 4.7 % longer. That is more than one part in a
hundred, twice, so by [the design document for the parser](design/parser.md) the count moves behind
a feature.

### The lexer needs no crate for fast byte search

The copy uses the crate `memchr` to find the ends of comments, strings and text blocks.

| Benchmark                 | The copy second in each turn                    | The copy first                                  |
| ------------------------- | ----------------------------------------------- | ----------------------------------------------- |
| `lex/comments-1m`         | 2.04 ms to 1.50 ms, 0.737, faster               | 2.01 ms to 1.51 ms, 0.750, faster               |
| `lex/markdown-1m`         | 2.89 ms to 2.53 ms, 0.877, faster               | 2.86 ms to 2.57 ms, 0.899, faster               |
| `lex/non-ascii-1m`        | 12.85 ms to 11.05 ms, 0.860, faster             | 12.98 ms to 11.12 ms, 0.857, faster             |
| `lex/literals-1m`         | 9.61 ms to 9.52 ms, 0.990, no difference seen   | 9.48 ms to 9.61 ms, 1.014, no difference seen   |
| `lex/members-1m`          | 10.15 ms to 10.15 ms, 1.000, no difference seen | 10.25 ms to 10.20 ms, 0.996, no difference seen |
| `lex/corpus-commons-lang` | 49.00 ms to 47.57 ms, 0.971, faster             | 49.37 ms to 47.98 ms, 0.972, faster             |

Long comments gain much. The corpus gains 3 % of lexing, which is about 1 % of parsing, since
`parse` runs the lexer. That is too little for a dependency.

### The index of lines can be faster, and needs no crate for it

One copy uses `memchr` to find the ends of lines:

| Benchmark                   | The copy second in each turn       | The copy first                     |
| --------------------------- | ---------------------------------- | ---------------------------------- |
| `lines/members-1m`          | 1.16 ms to 240.1 µs, 0.207, faster | 1.16 ms to 242.7 µs, 0.209, faster |
| `lines/comments-1m`         | 1.16 ms to 238.4 µs, 0.205, faster | 1.16 ms to 242.1 µs, 0.208, faster |
| `lines/non-ascii-1m`        | 1.12 ms to 182.9 µs, 0.164, faster | 1.12 ms to 182.8 µs, 0.163, faster |
| `lines/corpus-commons-lang` | 10.00 ms to 3.23 ms, 0.323, faster | 10.11 ms to 3.30 ms, 0.326, faster |

Another copy looks at eight bytes at a time, with the standard library alone and no `unsafe` code:

| Benchmark                   | The copy second in each turn       | The copy first                     |
| --------------------------- | ---------------------------------- | ---------------------------------- |
| `lines/members-1m`          | 1.16 ms to 152.1 µs, 0.131, faster | 1.17 ms to 151.4 µs, 0.129, faster |
| `lines/comments-1m`         | 1.15 ms to 152.0 µs, 0.132, faster | 1.16 ms to 149.7 µs, 0.129, faster |
| `lines/non-ascii-1m`        | 1.13 ms to 141.2 µs, 0.125, faster | 1.12 ms to 140.8 µs, 0.125, faster |
| `lines/corpus-commons-lang` | 10.08 ms to 2.76 ms, 0.274, faster | 10.00 ms to 2.76 ms, 0.276, faster |

The copy without the crate is the faster of the two, so the index needs no dependency either.

### Counting memory costs no time that can be seen

The copy leaves the system's allocator in place, and counts nothing. It was run in one order only.
It was faster in no benchmark, so no slowdown from counting could have been seen twice.

| Benchmark                   | The copy second in each turn                      |
| --------------------------- | ------------------------------------------------- |
| `lex/corpus-commons-lang`   | 49.17 ms to 49.37 ms, 1.004, no difference seen   |
| `parse/corpus-commons-lang` | 127.36 ms to 129.02 ms, 1.013, no difference seen |
| `lines/corpus-commons-lang` | 10.00 ms to 10.01 ms, 1.001, no difference seen   |
| `doc/corpus-commons-lang`   | 50.98 ms to 51.66 ms, 1.013, no difference seen   |
