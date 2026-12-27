import '../wire_values.dart' show Json;
import 'block.dart';
import 'note_page.dart';

List<Json> operations(NotePage page, List<PageStep> steps) {
  final sent = <Json>[];
  var now = page;
  for (final step in steps) {
    sent.add(step.toWire(now));
    now = step.on(now);
  }
  return sent;
}

Json _beside(NotePage page, Spot spot, String id) {
  final others = [
    for (final block in page.blocks)
      if (block.id != id) block.id,
  ];
  if (others.isEmpty) return const {};
  final after = spot.after;
  if (after != null && others.contains(after)) return {'after': after};
  final near = after == null ? 0 : spot.near.clamp(0, others.length);
  return near == 0 ? {'before': others.first} : {'after': others[near - 1]};
}

typedef Spot = ({String? after, int near});

sealed class PageStep {
  const PageStep();

  static PageStep? fromJson(Json json) {
    final spot = (
      after: json['after'] as String?,
      near: json['near'] as int? ?? 0,
    );
    return switch (json) {
      {'op': 'insert', 'block': final Json block} => InsertBlock(
        PageBlock.fromJson(block),
        spot,
      ),
      {'op': 'change', 'block': final Json block, 'was': final Json was} =>
        ChangeBlock(PageBlock.fromJson(block), PageBlock.fromJson(was)),
      {'op': 'move', 'id': final String id} => MoveBlock(id, spot),
      {'op': 'remove', 'id': final String id} => RemoveBlock(id),
      {'op': 'title', 'text': final String text} => TitlePage(text),
      {'op': 'kind', 'kind': final String kind} => KindPage(
        PageKind.named(kind),
      ),
      _ => null,
    };
  }

  String? get block => null;
  NotePage on(NotePage page);
  PageStep? undoneFrom(NotePage page);
  Json toJson();
  Json toWire(NotePage page);
}

Spot spotOf(NotePage page, int index) => (
  after: index <= 0 ? null : page.blocks[index - 1].id,
  near: index < 0 ? 0 : index,
);

int _place(List<PageBlock> blocks, Spot spot) {
  final after = spot.after;
  if (after == null) return 0;
  final at = blocks.indexWhere((block) => block.id == after);
  return at < 0 ? spot.near.clamp(0, blocks.length) : at + 1;
}

class InsertBlock extends PageStep {
  const InsertBlock(this.added, this.spot);
  final PageBlock added;
  final Spot spot;

  @override
  String get block => added.id;

  @override
  NotePage on(NotePage page) {
    if (page.at(added.id) >= 0) return page;
    final blocks = [...page.blocks];
    return page.copy(blocks: blocks..insert(_place(blocks, spot), added));
  }

  @override
  PageStep? undoneFrom(NotePage page) =>
      page.at(added.id) >= 0 ? null : RemoveBlock(added.id);

  @override
  Json toJson() => {
    'op': 'insert',
    'block': added.toJson(),
    'after': spot.after,
    'near': spot.near,
  };

  @override
  Json toWire(NotePage page) => {
    'type': 'insert',
    'block': added.toInput(),
    ..._beside(page, spot, added.id),
  };
}

class ChangeBlock extends PageStep {
  const ChangeBlock(this.changed, this.was);
  final PageBlock changed, was;

  @override
  String get block => changed.id;

  @override
  NotePage on(NotePage page) {
    final at = page.at(changed.id);
    if (at < 0) return page;
    return page.copy(blocks: [...page.blocks]..[at] = changed);
  }

  @override
  PageStep? undoneFrom(NotePage page) {
    final before = page.block(changed.id);
    return before == null || before == changed
        ? null
        : ChangeBlock(before, changed);
  }

  @override
  Json toJson() => {
    'op': 'change',
    'block': changed.toJson(),
    'was': was.toJson(),
  };

  @override
  Json toWire(NotePage page) => {
    'type': 'change',
    'block': changed.id,
    ...changed.changedFrom(page.block(changed.id) ?? was),
  };
}

class MoveBlock extends PageStep {
  const MoveBlock(this.id, this.spot);
  final String id;
  final Spot spot;

  @override
  String get block => id;

  @override
  NotePage on(NotePage page) {
    final at = page.at(id);
    if (at < 0 || spot.after == id) return page;
    final blocks = [...page.blocks];
    final moved = blocks.removeAt(at);
    return page.copy(blocks: blocks..insert(_place(blocks, spot), moved));
  }

  @override
  PageStep? undoneFrom(NotePage page) {
    final at = page.at(id);
    return at < 0 ? null : MoveBlock(id, spotOf(page, at));
  }

  @override
  Json toJson() => {
    'op': 'move',
    'id': id,
    'after': spot.after,
    'near': spot.near,
  };

  @override
  Json toWire(NotePage page) => {
    'type': 'move',
    'block': id,
    ..._beside(page, spot, id),
  };
}

class RemoveBlock extends PageStep {
  const RemoveBlock(this.id);
  final String id;

  @override
  String get block => id;

  @override
  NotePage on(NotePage page) => page.at(id) < 0
      ? page
      : page.copy(
          blocks: [
            for (final block in page.blocks)
              if (block.id != id) block,
          ],
        );

  @override
  PageStep? undoneFrom(NotePage page) {
    final at = page.at(id);
    return at < 0 ? null : InsertBlock(page.blocks[at], spotOf(page, at));
  }

  @override
  Json toJson() => {'op': 'remove', 'id': id};

  @override
  Json toWire(NotePage page) => {'type': 'remove', 'block': id};
}

class TitlePage extends PageStep {
  const TitlePage(this.text);
  final String text;

  @override
  NotePage on(NotePage page) => page.copy(title: text);

  @override
  PageStep? undoneFrom(NotePage page) =>
      page.title == text ? null : TitlePage(page.title);

  @override
  Json toJson() => {'op': 'title', 'text': text};

  @override
  Json toWire(NotePage page) => {'type': 'title', 'title': text};
}

class KindPage extends PageStep {
  const KindPage(this.kind);
  final PageKind kind;

  @override
  NotePage on(NotePage page) =>
      page.copy(card: page.card.having({'kind': kind.name}));

  @override
  PageStep? undoneFrom(NotePage page) =>
      page.card.kind == kind ? null : KindPage(page.card.kind);

  @override
  Json toJson() => {'op': 'kind', 'kind': kind.name};

  @override
  Json toWire(NotePage page) => {'type': 'kind', 'kind': kind.name};
}

NotePage replay(NotePage page, Iterable<PageStep> steps) =>
    steps.fold(page, (now, step) => step.on(now));

List<PageStep> undoing(NotePage page, List<PageStep> steps) {
  final back = <PageStep>[];
  var now = page;
  for (final step in steps) {
    if (step.undoneFrom(now) case final undo?) back.insert(0, undo);
    now = step.on(now);
  }
  return back;
}

List<PageStep> tightened(List<PageStep> steps, PageStep next) {
  if (next is TitlePage || next is KindPage) {
    return [
      for (final step in steps)
        if (step.runtimeType != next.runtimeType) step,
      next,
    ];
  }
  final last = steps.lastIndexWhere((step) => step.block == next.block);
  if (last < 0) return [...steps, next];
  final before = steps[last];
  if (next is ChangeBlock) {
    final merged = switch (before) {
      InsertBlock(:final spot) => InsertBlock(next.changed, spot),
      ChangeBlock(:final was) => ChangeBlock(next.changed, was),
      _ => null,
    };
    if (merged != null) return [...steps]..[last] = merged;
  }
  if (next is RemoveBlock &&
      steps.any((s) => s is InsertBlock && s.block == next.block) &&
      !steps.any(
        (s) => switch (s) {
          InsertBlock(:final spot) => spot.after == next.id,
          MoveBlock(:final spot) => spot.after == next.id,
          _ => false,
        },
      )) {
    return [
      for (final step in steps)
        if (step.block != next.block) step,
    ];
  }
  return [...steps, next];
}
