import '../wire_values.dart' show Json, items;
import 'block.dart';

enum PageKind {
  page,
  idea,
  person,
  question,
  story,
  book;

  static PageKind named(Object? wire) =>
      values.where((kind) => kind.name == wire).firstOrNull ?? page;
}

class PageCard {
  const PageCard(this.json);

  factory PageCard.fresh(String id, {String? book, required int now}) =>
      PageCard({
        'id': id,
        'title': '',
        'kind': 'page',
        'book': ?book,
        'layout': 'plain',
        'author': 'reader',
        'revision': 0,
        'preview': '',
        'createdAt': now,
        'updatedAt': now,
      });

  static const longest = 200;

  final Json json;

  String get id => json['id'] as String;
  String get title => json['title'] as String? ?? '';
  String get preview => json['preview'] as String? ?? '';
  String? get found => json['found'] as String?;
  String? get book => json['book'] as String?;
  PageKind get kind => PageKind.named(json['kind']);
  int? get chapter => (json['chapter'] as num?)?.toInt();
  String? get chapterTitle => json['chapterTitle'] as String?;
  int get revision => (json['revision'] as num?)?.toInt() ?? 0;
  int get changed => (json['updatedAt'] as num?)?.toInt() ?? 0;
  bool get byAgent => json['author'] == 'agent';

  PageCard having(Json next) => PageCard({...json, ...next});
}

typedef PageLink = ({
  String page,
  String title,
  PageKind kind,
  String? book,
  String block,
  String text,
});

PageLink _link(Json json) => (
  page: json['page'] as String,
  title: json['title'] as String? ?? '',
  kind: PageKind.named(json['kind']),
  book: json['book'] as String?,
  block: json['block'] as String? ?? '',
  text: json['text'] as String? ?? '',
);

class NotePage {
  const NotePage({
    required this.card,
    this.blocks = const [],
    this.links = const [],
    this.linkedFrom = const [],
    this.shownAs,
    this.chapterTitles = const {},
  });

  factory NotePage.fromJson(Json json) => NotePage(
    card: PageCard(json['page'] as Json),
    blocks: List.unmodifiable(items(json, 'blocks').map(PageBlock.fromJson)),
    links: List.unmodifiable(items(json, 'links').map(_link)),
    linkedFrom: List.unmodifiable(items(json, 'linkedFrom').map(_link)),
    shownAs: json['shownAs'] as String?,
    chapterTitles: {
      for (final named in items(json, 'chapterTitles'))
        named['block'] as String: named['title'] as String,
    },
  );

  final PageCard card;
  final List<PageBlock> blocks;
  final List<PageLink> links, linkedFrom;
  final String? shownAs;
  final Map<String, String> chapterTitles;

  String get id => card.id;
  String get title => card.title;
  int get revision => card.revision;
  bool get empty =>
      title.trim().isEmpty &&
      blocks.every((block) => block.typed && block.text.trim().isEmpty);

  int at(String id) => blocks.indexWhere((block) => block.id == id);
  PageBlock? block(String id) =>
      blocks.where((block) => block.id == id).firstOrNull;
  String titleOf(PageBlock block) =>
      links
          .where((link) => link.page == block.linked)
          .map((link) => link.title)
          .where((title) => title.isNotEmpty)
          .firstOrNull ??
      block.text;

  NotePage copy({PageCard? card, String? title, List<PageBlock>? blocks}) =>
      NotePage(
        card: title == null
            ? card ?? this.card
            : (card ?? this.card).having({'title': title}),
        blocks: blocks == null ? this.blocks : List.unmodifiable(blocks),
        links: links,
        linkedFrom: linkedFrom,
        shownAs: shownAs,
        chapterTitles: chapterTitles,
      );

  Json toJson() => {
    'page': card.json,
    'blocks': [for (final block in blocks) block.toJson()],
    'links': [for (final link in links) _unlink(link)],
    'linkedFrom': [for (final link in linkedFrom) _unlink(link)],
    'shownAs': ?shownAs,
  };
}

Json _unlink(PageLink link) => {
  'page': link.page,
  'title': link.title,
  'kind': link.kind.name,
  'book': ?link.book,
  'block': link.block,
  'text': link.text,
};
