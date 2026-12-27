import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/answer_source.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../chapter_name.dart' show namedChapter;
import '../i18n/language.dart';
import '../study/book_lines.dart';
import 'look.dart';

extension SourceWords on ReaderStrings {
  String markFor(List<AnswerSource> sources) {
    final first = sources.first;
    if (first.kind == SourceKind.web) {
      final more = sources.length - 1;
      return more == 0 ? first.site : '${first.site} +$more';
    }
    if (first.kind == SourceKind.chat) {
      final titles = {for (final source in sources) ?source.chatTitle};
      if (titles.isEmpty) return answerMarkChat;
      final more = titles.length - 1;
      return '${shortName(titles.first)}${more == 0 ? '' : ' +$more'}';
    }
    if (first.kind == SourceKind.note) {
      final titles = {for (final source in sources) ?source.noteTitle};
      if (titles.isEmpty) return answerMarkNote;
      final more = titles.length - 1;
      return '${shortName(titles.first)}${more == 0 ? '' : ' +$more'}';
    }
    final spans = chapterSpans(sources);
    if (spans.isEmpty) {
      final label = placed(first.label);
      return label.length <= 18 ? label : '${label.substring(0, 17).trim()}…';
    }
    final chapters = spans.fold(0, (sum, s) => sum + s.to - s.from + 1);
    final (:from, :to) = spans.first;
    if (chapters == 1) return answerMarkOne(from);
    if (chapters == 2) {
      return answerMarkTwo(from, spans.length == 1 ? to : spans.last.from);
    }
    if (spans.length == 1) return answerMarkSpan(from, to);
    return answerMarkMore(from, chapters - 1);
  }

  String placeOf(AnswerSource source) {
    if (source.kind == SourceKind.web) return source.site;
    if (source.kind == SourceKind.chat) {
      return source.chatTitle ?? answerMarkChat;
    }
    if (source.kind == SourceKind.note) {
      final title = source.noteTitle;
      if (title != null) return answerFromNote(title);
      return source.page == null ? answerNoteDeleted : answerFromNoteLine;
    }
    return namedChapter(this, source.chapter, source.title) ??
        placed(source.label).replaceAll(' · ', ', ');
  }

  String nameOf(AnswerSource source) {
    if (source.kind == SourceKind.note) {
      return source.quote ?? source.noteTitle ?? placeOf(source);
    }
    final label = source.label.trim();
    final web = source.kind == SourceKind.web;
    return label.isEmpty || web && label == source.url
        ? web
              ? source.site
              : answerMarkChat
        : label;
  }
}

List<List<AnswerSource>> markGroups(List<AnswerSource> sources) => [
  for (final kind in SourceKind.values)
    if (sources.where((s) => s.kind == kind).toList() case final some
        when some.isNotEmpty)
      some,
];

class SourceMark extends StatelessWidget {
  const SourceMark(
    this.sources, {
    required this.open,
    required this.run,
    super.key,
    this.spaced = false,
  });
  final bool spaced;
  final List<AnswerSource> sources;
  final bool open;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final look = AnswerType.of(context);
    final tone = Tones.of(context);
    final words = context.words;
    final web = sources.first.kind == SourceKind.web;
    final color = open ? tone.canvas : look.mark.color!;
    final face = AnimatedContainer(
      duration: motion(context, 180),
      curve: curve,
      height: 19.5,
      padding: const EdgeInsets.symmetric(horizontal: 7),
      decoration: ShapeDecoration(
        color: open
            ? tone.ink
            : tone.ink.withValues(alpha: tone == Tones.paper ? .08 : .13),
        shape: const StadiumBorder(),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (web) ...[
            WpGlyph(Icons.language, size: 11, color: color),
            gap(3.5),
          ],
          Flexible(
            child: Text(
              words.markFor(sources),
              style: look.mark.copyWith(color: color),
              textScaler: TextScaler.noScaling,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ],
      ),
    );
    return SelectionContainer.disabled(
      child: Semantics(
        button: true,
        expanded: open,
        label:
            '${words.markFor(sources)}. ${web ? words.answerShowSite : words.answerShowPassage}',
        excludeSemantics: true,
        onTap: run,
        child: _ReachMark(
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () {
              Haptics.selection();
              run();
            },
            child: Padding(
              padding: EdgeInsetsDirectional.only(
                start: spaced ? 1 : 5,
                end: 1,
              ),
              child: face,
            ),
          ),
        ),
      ),
    );
  }
}

class SourceReach extends SingleChildRenderObjectWidget {
  const SourceReach({super.child, super.key});
  @override
  RenderObject createRenderObject(BuildContext context) => _RenderReach();
}

class _RenderReach extends RenderProxyBox {
  final marks = <_RenderMark>{};

  static const _target = 44.0;

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) {
    _RenderMark? nearest;
    var least = double.infinity;
    for (final mark in marks) {
      if (!mark.hasSize) continue;
      final box = MatrixUtils.transformRect(
        mark.getTransformTo(this),
        Offset.zero & mark.size,
      );
      final reach = Rect.fromCenter(
        center: box.center,
        width: box.width < _target ? _target : box.width + 8,
        height: _target,
      );
      if (!reach.contains(position)) continue;
      final away = (box.center - position).distance;
      if (away < least) {
        least = away;
        nearest = mark;
      }
    }
    final mark = nearest;
    if (mark == null) return super.hitTestChildren(result, position: position);
    return result.addWithPaintTransform(
      transform: mark.getTransformTo(this),
      position: position,
      hitTest: (inner, _) =>
          mark.hitTest(inner, position: mark.size.center(Offset.zero)),
    );
  }
}

class _ReachMark extends SingleChildRenderObjectWidget {
  const _ReachMark({super.child});
  @override
  RenderObject createRenderObject(BuildContext context) => _RenderMark();
}

class _RenderMark extends RenderProxyBox {
  _RenderReach? _reach;

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    RenderObject? above = parent;
    while (above != null && above is! _RenderReach) {
      above = above.parent;
    }
    _reach = above as _RenderReach?;
    _reach?.marks.add(this);
  }

  @override
  void detach() {
    _reach?.marks.remove(this);
    _reach = null;
    super.detach();
  }
}
