import '../../data/api.dart';
import '../../domain/catch_up.dart';
import '../sample_novel.dart';

class CatchUpBook {
  const CatchUpBook({
    required this.title,
    required this.author,
    required this.source,
    required this.headings,
    required this.page,
    required this.stop,
    required this.story,
    required this.percent,
    required this.left,
    this.cover,
  });
  final String title, author, source, page, stop, left;
  final int percent;
  final String? cover;
  final List<String> headings;
  final CatchUp story;

  int get chapter => story.chapter;
}

class CatchUpEdition extends SampleNovel {
  CatchUpEdition(this.book, {this.whole = const {}, this.lookingBack = false});
  final CatchUpBook book;
  final Map<int, String> whole;
  final bool lookingBack;

  @override
  List<String> get titles => book.headings;

  @override
  String text(String title) {
    final at = titles.indexOf(title) + 1;
    final words = whole[at] ?? (at == book.chapter ? book.page : '');
    return words.isEmpty ? title : '$title\n\n$words';
  }

  int get _stop => text(titles[book.chapter - 1]).indexOf(book.stop);

  @override
  Json get place {
    final words = text(titles[book.chapter - 1]);
    return {
      'href': _href(book.chapter - 1),
      'offset': lookingBack
          ? breakBefore(
              words,
              _stop,
              heading: titles[book.chapter - 1].length + 2,
            )
          : _stop,
      'revision': 1,
      'editionId': 'sample-0',
    };
  }

  static String _href(int at) => at < 10 ? 'abcdefghij'[at] : 'c$at';
}

const _ones = ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'];
const _tens = ['', 'X', 'XX', 'XXX', 'XL', 'L', 'LX'];

List<String> romanChapters(int count) => [
  for (var n = 1; n <= count; n++) 'Chapter ${_tens[n ~/ 10]}${_ones[n % 10]}',
];
