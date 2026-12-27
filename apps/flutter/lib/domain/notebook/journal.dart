import '../study_entry.dart' show notePiece;
import '../wire_values.dart' show Json, items;
import 'note_page.dart';

enum ScrapKind { highlight, note, question }

class Scrap {
  const Scrap(this.json);
  final Json json;

  String get id => json['id'] as String;
  ScrapKind get kind => switch (json['kind']) {
    'highlight' => ScrapKind.highlight,
    'question' => ScrapKind.question,
    _ => ScrapKind.note,
  };
  String get quote => json['quote'] as String? ?? '';
  String get text => notePiece(json['text'] as String? ?? '');
  int? get chapter => (json['chapter'] as num?)?.toInt();
  String? get chapterTitle => json['chapterTitle'] as String?;
  String? get thread => json['thread'] as String?;
  int get made => (json['createdAt'] as num?)?.toInt() ?? 0;
  ({String href, int start, int end})? get spot => switch (json) {
    {'href': final String href, 'start': final num start, 'end': final num end}
        when href.isNotEmpty =>
      (href: href, start: start.toInt(), end: end.toInt()),
    _ => null,
  };
}

class OpenQuestion {
  const OpenQuestion(this.json);
  final Json json;

  String get page => json['page'] as String;
  String get title => json['title'] as String? ?? '';
  String get block => json['block'] as String;
  String get text => json['text'] as String? ?? '';
  int? get chapter => (json['chapter'] as num?)?.toInt();
  String? get chapterTitle => json['chapterTitle'] as String?;
}

class Journal {
  const Journal({
    required this.book,
    this.title = '',
    this.pages = const [],
    this.pageCount = 0,
    this.questions = const [],
    this.scraps = const [],
    this.scrapCount = 0,
    this.next,
    this.canMakeOnePage = false,
    this.unnumbered = const {},
  });

  factory Journal.fromJson(Json json) => Journal(
    book: json['book'] as String,
    title: json['title'] as String? ?? '',
    pages: [for (final page in items(json, 'pages')) PageCard(page)],
    pageCount: (json['pageCount'] as num?)?.toInt() ?? 0,
    questions: [
      for (final question in items(json, 'questions')) OpenQuestion(question),
    ],
    scraps: [for (final scrap in items(json, 'scraps')) Scrap(scrap)],
    scrapCount: (json['scrapCount'] as num?)?.toInt() ?? 0,
    next: json['next'] as String?,
    canMakeOnePage: json['canMakeOnePage'] == true,
    unnumbered: {
      for (final chapter in items(json, 'unnumbered'))
        chapter['title'] as String: (chapter['after'] as num?)?.toInt() ?? 0,
    },
  );

  final String book, title;
  final List<PageCard> pages;
  final List<OpenQuestion> questions;
  final List<Scrap> scraps;
  final int pageCount, scrapCount;
  final String? next;
  final bool canMakeOnePage;
  final Map<String, int> unnumbered;

  PageCard? get onePage =>
      pages.where((page) => page.kind == PageKind.book).firstOrNull;

  bool get empty => pages.isEmpty && scraps.isEmpty;

  Journal older(Journal more) => Journal(
    book: book,
    title: title,
    pages: pages,
    pageCount: pageCount,
    questions: questions,
    scraps: [
      ...scraps,
      for (final scrap in more.scraps)
        if (!scraps.any((known) => known.id == scrap.id)) scrap,
    ],
    scrapCount: scrapCount,
    next: more.next,
    canMakeOnePage: canMakeOnePage,
    unnumbered: {...more.unnumbered, ...unnumbered},
  );
}

typedef JournalPlace = ({int? chapter, String? name});

class JournalStretch {
  JournalStretch(this.place);
  final JournalPlace place;
  int? get chapter => place.chapter;
  final pages = <PageCard>[];
  final questions = <OpenQuestion>[];
  final scraps = <Scrap>[];

  String? get title => [
    place.name,
    for (final page in pages) page.chapterTitle,
    for (final question in questions)
      if (question.chapter == chapter) question.chapterTitle,
    for (final scrap in scraps) scrap.chapterTitle,
  ].nonNulls.firstOrNull;
}

typedef JournalThread = ({
  List<PageCard> people,
  List<JournalStretch> read,
  List<JournalStretch> later,
  JournalStretch? loose,
});

JournalThread threadOf(Journal journal, {int? here}) {
  final stretches = <JournalPlace, JournalStretch>{};
  JournalStretch at(int? chapter, String? title) {
    final name = title?.trim() ?? '';
    final place = (
      chapter: chapter,
      name: chapter != null || name.isEmpty ? null : name,
    );
    return stretches[place] ??= JournalStretch(place);
  }

  final pages = {for (final page in journal.pages) page.id: page};
  for (final page in journal.pages.reversed) {
    if (page.kind != PageKind.person && page.kind != PageKind.book) {
      at(page.chapter, page.chapterTitle).pages.add(page);
    }
  }
  for (final question in journal.questions) {
    final own = question.chapter != null || question.chapterTitle != null;
    final page = own ? null : pages[question.page];
    at(
      question.chapter ?? page?.chapter,
      question.chapterTitle ?? page?.chapterTitle,
    ).questions.add(question);
  }
  final scraps = [...journal.scraps]..sort(_inBook);
  for (final scrap in scraps) {
    at(scrap.chapter, scrap.chapterTitle).scraps.add(scrap);
  }
  final loose = stretches.remove((chapter: null, name: null));
  final order = journal.unnumbered.keys.toList();
  (int, int) spot(JournalStretch stretch) => switch (stretch.place) {
    (chapter: final int number, name: _) => (number, -1),
    (chapter: _, name: final name) => (
      journal.unnumbered[name] ?? 0,
      order.indexOf(name ?? ''),
    ),
  };
  final placed = stretches.values.toList()
    ..sort((a, b) {
      final (one, two) = (spot(a), spot(b));
      final apart = one.$1.compareTo(two.$1);
      return apart == 0 ? one.$2.compareTo(two.$2) : apart;
    });
  return (
    people: [
      for (final page in journal.pages)
        if (page.kind == PageKind.person) page,
    ],
    read: [
      for (final stretch in placed)
        if (here == null || spot(stretch).$1 <= here) stretch,
    ],
    later: [
      for (final stretch in placed)
        if (here != null && spot(stretch).$1 > here) stretch,
    ],
    loose: loose,
  );
}

int _inBook(Scrap a, Scrap b) {
  final one = a.spot, two = b.spot;
  if (one != null && two != null && one.href == two.href) {
    return one.start.compareTo(two.start);
  }
  return a.made.compareTo(b.made);
}

typedef BookNotes = ({
  String book,
  String title,
  int pages,
  int notes,
  int changed,
});
typedef Insight = ({String text, String change, String page, bool first});

enum NotesRest { daily, plan }

class NotebookHome {
  const NotebookHome({
    this.recent = const [],
    this.books = const [],
    this.worth,
    this.rest,
  });

  factory NotebookHome.fromJson(Json json) => NotebookHome(
    recent: [for (final page in items(json, 'recent')) PageCard(page)],
    books: [
      for (final book in items(json, 'books'))
        (
          book: book['book'] as String,
          title: book['title'] as String? ?? '',
          pages: (book['pages'] as num?)?.toInt() ?? 0,
          notes: (book['notes'] as num?)?.toInt() ?? 0,
          changed: (book['updatedAt'] as num?)?.toInt() ?? 0,
        ),
    ],
    worth: switch (json['worthKnowing']) {
      {
            'text': final String text,
            'change': final String change,
            'page': final String page,
          } &&
          final Json told =>
        (text: text, change: change, page: page, first: told['first'] == true),
      _ => null,
    },
    rest: switch (json['resting']) {
      'daily' => NotesRest.daily,
      'plan' => NotesRest.plan,
      _ => null,
    },
  );

  final List<PageCard> recent;
  final List<BookNotes> books;
  final Insight? worth;
  final NotesRest? rest;

  bool get empty => recent.isEmpty && books.isEmpty;
}
