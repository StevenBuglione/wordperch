import '../notebook_visuals/note_sheet.dart';
import '../quotation.dart';
import 'block.dart';
import 'note_page.dart';

const mostSheetPoints = 120;

SheetLayout layoutNamed(Object? wire) => switch (wire) {
  'questions' => SheetLayout.questions,
  'cards' => SheetLayout.cards,
  _ => SheetLayout.kept,
};

String layoutWire(SheetLayout layout) =>
    layout == SheetLayout.kept ? 'plain' : layout.name;

String? _field(PageBlock block, String name) => switch (block.fields[name]) {
  final String words when words.trim().isNotEmpty => words.trim(),
  _ => null,
};

bool _written(PageBlock block) => switch (block.kind) {
  LineKind.paragraph ||
  LineKind.list ||
  LineKind.ordered ||
  LineKind.checklist ||
  LineKind.callout ||
  LineKind.passage => block.text.trim().isNotEmpty,
  LineKind.prompt => block.answer.trim().isNotEmpty,
  _ => false,
};

SheetNote pageSheet(
  NotePage page, {
  List<PageBlock>? blocks,
  String? Function(int? chapter, String? title)? place,
  String language = 'en',
}) {
  final points = <SheetPoint>[];
  String? heading;
  String? told;
  for (final block in blocks ?? page.blocks) {
    if (block.kind == LineKind.heading) {
      heading = block.text.trim();
      continue;
    }
    if (!_written(block)) continue;
    final question = block.kind == LineKind.prompt
        ? block.text.trim()
        : _field(block, 'cue');
    final where = question == null
        ? place?.call(block.chapter, page.chapterTitles[block.id])
        : null;
    points.add(
      SheetPoint(
        block.id,
        switch (block.kind) {
          LineKind.prompt => block.answer.trim(),
          LineKind.passage => quotedIn(language, block.text.trim()),
          _ => block.text.trim(),
        },
        question: question,
        heading: _field(block, 'name') ?? (heading == '' ? null : heading),
        place: where == told ? null : where,
      ),
    );
    heading = null;
    told = where;
  }
  return SheetNote(id: page.id, title: page.title, points: points);
}

List<int> besideSheet(NotePage page) => [
  for (final (i, block) in page.blocks.indexed)
    if (!_written(block) &&
        block.kind != LineKind.heading &&
        block.kind != LineKind.divider &&
        (block.kind != LineKind.prompt || block.text.trim().isNotEmpty) &&
        (block.kind == null || !block.typed || block.text.trim().isNotEmpty))
      i,
];

List<PageLink> linkedBeside(NotePage page) {
  final told = {
    for (final block in page.blocks)
      if (!block.typed && !block.exact) ?block.linked,
  };
  return [
    for (final link in page.links)
      if (told.add(link.page)) link,
  ];
}

SheetLayout? drawnAs(NotePage page) {
  final own = layoutNamed(page.card.json['layout']);
  final layout = own == SheetLayout.kept ? layoutNamed(page.shownAs) : own;
  if (layout == SheetLayout.kept) return null;
  final points = pageSheet(page).points.length;
  return points == 0 || points > mostSheetPoints ? null : layout;
}
