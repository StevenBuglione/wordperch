import '../wire_values.dart' show Json;
import 'block.dart';
import 'marks.dart';
import 'note_page.dart';
import 'steps.dart';

typedef Caret = ({String block, int offset});
typedef Edit = ({List<PageStep> steps, Caret? caret});

const _none = (steps: <PageStep>[], caret: null);

LineKind? following(LineKind? kind) => switch (kind) {
  LineKind.list || LineKind.ordered || LineKind.checklist => kind,
  _ => LineKind.paragraph,
};

Edit breakLine(NotePage page, String id, int offset, String fresh) {
  final at = page.at(id);
  if (at < 0) return _none;
  final block = page.blocks[at];
  final kind = block.kind;
  if (block.text.isEmpty && (kind?.listed ?? false)) {
    return (
      steps: [ChangeBlock(plainly(block, LineKind.paragraph), block)],
      caret: (block: id, offset: 0),
    );
  }
  final cut = offset.clamp(0, block.text.length);
  final tail = block.text.substring(cut);
  return (
    steps: [
      if (tail.isNotEmpty)
        ChangeBlock(
          block.copy(
            text: block.text.substring(0, cut),
            marks: marksWithin(block.marks, 0, cut),
          ),
          block,
        ),
      InsertBlock(
        PageBlock(
          id: fresh,
          wire: following(kind)!.name,
          text: tail,
          depth: following(kind) == kind ? block.depth : 0,
          fields: startingFields(following(kind)!),
          marks: marksWithin(block.marks, cut, block.text.length),
        ),
        (after: id, near: at + 1),
      ),
    ],
    caret: (block: fresh, offset: 0),
  );
}

Edit joinBack(NotePage page, String id) {
  final at = page.at(id);
  if (at < 0) return _none;
  final block = page.blocks[at];
  if (block.kind != LineKind.paragraph) {
    return (
      steps: [ChangeBlock(plainly(block, LineKind.paragraph), block)],
      caret: (block: id, offset: 0),
    );
  }
  if (at == 0) return _none;
  final before = page.blocks[at - 1];
  if (!before.typed) {
    return block.text.isEmpty
        ? (steps: [RemoveBlock(id)], caret: null)
        : (steps: [RemoveBlock(before.id)], caret: (block: id, offset: 0));
  }
  return (
    steps: [
      if (block.text.isNotEmpty)
        ChangeBlock(
          before.copy(
            text: before.text + block.text,
            marks: marksJoined(
              before.marks,
              before.text.length,
              block.marks,
              block.text.length,
            ),
          ),
          before,
        ),
      RemoveBlock(id),
    ],
    caret: (block: before.id, offset: before.text.length),
  );
}

Edit pasteLines(
  NotePage page,
  String id,
  String written,
  String Function() fresh,
) {
  final at = page.at(id);
  final lines = written.split(RegExp(r'\r\n|\r|\n'));
  if (at < 0 || lines.length < 2) return _none;
  final block = page.blocks[at];
  final kept = [
    lines.first,
    ...lines.skip(1).where((line) => line.trim().isNotEmpty),
  ];
  final steps = <PageStep>[
    if (kept.first != block.text) ChangeBlock(block.written(kept.first), block),
  ];
  var after = id;
  for (final (i, line) in kept.skip(1).indexed) {
    final next = fresh();
    steps.add(
      InsertBlock(
        PageBlock(
          id: next,
          wire: following(block.kind)!.name,
          text: line,
          fields: startingFields(following(block.kind)!),
        ),
        (after: after, near: at + 1 + i),
      ),
    );
    after = next;
  }
  return (steps: steps, caret: (block: after, offset: kept.last.length));
}

Json startingFields(LineKind kind) => switch (kind) {
  LineKind.checklist => const {'checked': false},
  LineKind.heading => const {'level': 2},
  _ => const {},
};

PageBlock plainly(PageBlock block, LineKind kind) => block.copy(
  kind: kind,
  depth: kind.listed ? block.depth : 0,
  fields: {
    for (final field in block.fields.entries)
      if (!const {'checked', 'level'}.contains(field.key))
        field.key: field.value,
    ...startingFields(kind),
  },
);

List<PageStep> movedBy(NotePage page, String id, int distance) {
  final at = page.at(id);
  final to = at + distance;
  if (at < 0 || distance == 0 || to < 0 || to >= page.blocks.length) {
    return const [];
  }
  return movedTo(page, id, to);
}

List<PageStep> movedTo(NotePage page, String id, int to) {
  final at = page.at(id);
  if (at < 0) return const [];
  final rest = [
    for (final block in page.blocks)
      if (block.id != id) block.id,
  ];
  final target = to.clamp(0, rest.length);
  if (target == at) return const [];
  return [
    MoveBlock(id, (after: target == 0 ? null : rest[target - 1], near: target)),
  ];
}

int numberOf(NotePage page, int index) {
  var number = 1;
  for (var i = index - 1; i >= 0; i--) {
    if (page.blocks[i].kind != LineKind.ordered) break;
    number++;
  }
  return number;
}
