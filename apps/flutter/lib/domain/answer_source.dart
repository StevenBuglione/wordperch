import 'chat_shelf.dart' show untitledChat;
import 'wire_values.dart';

enum SourceKind { book, web, chat, note }

class AnswerSource {
  const AnswerSource({
    required this.kind,
    required this.label,
    this.n,
    this.chapter,
    this.title,
    this.quote,
    this.before,
    this.after,
    this.href,
    this.start,
    this.end,
    this.url,
    this.thread,
    this.page,
    this.block,
    this.book,
  });

  factory AnswerSource.read(Json part) => AnswerSource(
    kind: switch (part['origin']) {
      'web' => SourceKind.web,
      'chat' => SourceKind.chat,
      'note' => SourceKind.note,
      _ => SourceKind.book,
    },
    label: part['label'] as String? ?? '',
    n: part['n'] as int?,
    chapter: part['chapter'] as int?,
    title: part['chapterTitle'] as String?,
    quote: part['quote'] as String?,
    before: part['before'] as String?,
    after: part['after'] as String?,
    href: part['href'] as String?,
    start: part['start'] as int?,
    end: part['end'] as int?,
    url: part['url'] as String?,
    thread: part['thread'] as String?,
    page: part['page'] as String?,
    block: part['block'] as String?,
    book: part['book'] as String?,
  );

  final SourceKind kind;
  final String label;
  final int? n, chapter, start, end;
  final String? title,
      quote,
      before,
      after,
      href,
      url,
      thread,
      page,
      block,
      book;

  bool get whole => kind == SourceKind.book && book != null && href == null;
  bool get inBookWords =>
      kind == SourceKind.book && (quote != null || after != null);

  bool get placed => href != null && start != null && onPage != null;

  bool get cut {
    final said = quote, from = start, to = end;
    return said != null &&
        from != null &&
        to != null &&
        said.endsWith('…') &&
        said.length - 1 == to - from;
  }

  String? get onPage {
    final said = quote;
    if (said == null || said.trim().isEmpty || start == null || end == null) {
      return null;
    }
    return cut ? said.substring(0, said.length - 1) : said;
  }

  String get site => siteOf(url ?? '');

  static const _unnamed = {
    'Another chat about this book',
    'Another chat in this project',
    'A chat from later in this book',
    'A chat you deleted',
    untitledChat,
  };

  static const _unnamedNote = {'Your notes', 'A note you deleted'};

  String? get noteTitle {
    final name = label.trim();
    final known = kind == SourceKind.note && page != null;
    return known && name.isNotEmpty && !_unnamedNote.contains(name)
        ? name
        : null;
  }

  String? get chatTitle {
    final name = label.trim();
    final known = kind == SourceKind.chat && thread != null;
    return known && name.isNotEmpty && !_unnamed.contains(name) ? name : null;
  }
}

String siteOf(String url) =>
    (Uri.tryParse(url)?.host ?? '').replaceFirst(RegExp('^www\\.'), '');

String shortName(String name, {int most = 22}) {
  if (name.length <= most) return name;
  final cut = name.substring(0, most);
  final word = cut.lastIndexOf(' ');
  final kept = word < most ~/ 2
      ? cut.substring(0, most - 1)
      : cut.substring(0, word);
  return '${kept.replaceFirst(RegExp(r'[\s,;:.–—-]+$'), '')}…';
}

List<AnswerSource> inBookOrder(Iterable<AnswerSource> sources) {
  final sorted = sources.indexed.toList()
    ..sort((a, b) {
      final kinds = a.$2.kind.index - b.$2.kind.index;
      if (kinds != 0) return kinds;
      final chapters = (a.$2.chapter ?? 1 << 20) - (b.$2.chapter ?? 1 << 20);
      if (chapters != 0) return chapters;
      final places = (a.$2.start ?? 0) - (b.$2.start ?? 0);
      return places != 0 ? places : a.$1 - b.$1;
    });
  return [for (final (_, source) in sorted) source];
}

List<AnswerSource> usedSources(String body, List<AnswerSource> sources) {
  final said = {
    for (final mark in citationMarks.allMatches(body))
      for (final number in _number.allMatches(mark[0]!)) int.parse(number[0]!),
  };
  if (said.isEmpty || sources.every((s) => s.n == null)) {
    return inBookOrder(sources);
  }
  return inBookOrder(sources.where((s) => said.contains(s.n)));
}

final citationMarks = RegExp(r'(?:\s?\[\d{1,3}(?:\s?,\s?\d{1,3})*\])+');
final _number = RegExp(r'\d+');

List<AnswerSource> citedBy(String mark, List<AnswerSource> sources) {
  final numbers = {
    for (final number in _number.allMatches(mark)) int.parse(number[0]!),
  };
  return inBookOrder(sources.where((s) => numbers.contains(s.n)));
}

typedef ChapterSpan = ({int from, int to});

List<ChapterSpan> chapterSpans(Iterable<AnswerSource> sources) {
  final chapters = {
    for (final source in sources)
      if (source.kind == SourceKind.book) ?source.chapter,
  }.toList()..sort();
  final spans = <ChapterSpan>[];
  for (final chapter in chapters) {
    if (spans.isNotEmpty && spans.last.to == chapter - 1) {
      spans.last = (from: spans.last.from, to: chapter);
    } else {
      spans.add((from: chapter, to: chapter));
    }
  }
  return spans;
}
