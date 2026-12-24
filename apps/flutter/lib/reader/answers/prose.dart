import 'dart:math' as math;

import 'package:markdown/markdown.dart' as md;
import 'package:material_ui/material_ui.dart';

import '../../domain/answer_chart.dart';
import '../../domain/answer_source.dart';
import '../../domain/answer_table.dart' show readsRightToLeft;
import '../../domain/answer_words.dart';
import '../../kit.dart';
import '../../ui/answer_card.dart';
import '../../ui/wp_glyph.dart';
import '../chat/answer_chart.dart';
import '../i18n/language.dart';
import 'doors.dart';
import 'glue.dart';
import 'look.dart';
import 'marks.dart';
import 'passage.dart';
import 'table.dart';

class AnswerProse extends StatefulWidget {
  const AnswerProse(
    this.source, {
    this.sources = const [],
    this.place,
    this.grows,
    this.arriving = false,
    this.ahead = double.infinity,
    super.key,
  });
  final String source;
  final List<AnswerSource> sources;
  final OpenPlace? place;
  final ValueChanged<bool>? grows;
  final bool arriving;
  final double ahead;

  static const trail = 26.0;

  @override
  State<AnswerProse> createState() => _AnswerProseState();
}

class _AnswerProseState extends State<AnswerProse> {
  String? parsed;
  List<md.Node> nodes = const [];
  int? open;

  void _parse() {
    final said = listed(widget.source);
    final text = readableMaths(widget.arriving ? settledMarks(said) : said);
    if (text == parsed) return;
    parsed = text;
    nodes = md.Document(
      extensionSet: md.ExtensionSet.gitHubFlavored,
      encodeHtml: false,
    ).parse(text);
  }

  void _toggle(int mark) {
    final opens = open != mark;
    widget.grows?.call(opens);
    setState(() => open = opens ? mark : null);
  }

  @override
  Widget build(BuildContext context) {
    _parse();
    final blocks = SourceReach(
      child: Builder(
        builder: (context) => ProseSetter(
          context,
          widget,
          open: open,
          toggle: _toggle,
          total: nodes.fold(0, (sum, n) => sum + visibleLength(n.textContent)),
        ).column(nodes),
      ),
    );
    return readsRightToLeft(widget.source)
        ? Directionality(textDirection: TextDirection.rtl, child: blocks)
        : blocks;
  }
}

int visibleLength(String words) => words.replaceAll(citationMarks, '').length;

class ProseSetter {
  ProseSetter(
    this.context,
    this.prose, {
    required this.open,
    required this.toggle,
    required this.total,
  }) : look = AnswerType.of(context);
  final BuildContext context;
  final AnswerProse prose;
  final AnswerType look;
  final int? open;
  final ValueChanged<int> toggle;
  final int total;
  int _mark = 0, _at = 0;
  String? _before;
  List<AnswerSource>? _opened;

  double get _em => MediaQuery.textScalerOf(context).scale(AnswerType.size);

  Widget column(List<md.Node> nodes) {
    final children = <Widget>[];
    var led = false;
    for (final (i, node) in nodes.indexed) {
      final runIn = _runIn(node);
      final tag = node is md.Element ? node.tag : 'p';
      final heading = RegExp(r'^h\d$').hasMatch(tag);
      if (i > 0) {
        children.add(
          gap(
            led
                ? 7
                : heading || runIn != null
                ? 24
                : AnswerType.paragraph,
          ),
        );
      }
      led = heading || runIn != null && runIn.rest.isEmpty;
      if (runIn case (:final head, :final rest)) {
        children.add(_heading([head], look.small));
        if (rest.isNotEmpty) {
          children
            ..add(gap(3))
            ..add(line(rest, look.body));
        }
      } else {
        children.add(block(node));
      }
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: children,
    );
  }

  ({md.Element head, List<md.Node> rest})? _runIn(md.Node node) {
    if (node is! md.Element || node.tag != 'p') return null;
    final all = node.children ?? const <md.Node>[];
    final first = all.firstOrNull;
    if (first is! md.Element || first.tag != 'strong') return null;
    final said = first.textContent.trim();
    if (said.length < 9 || !said.contains(' ') || said.length > 70) return null;
    final alone = all.length == 1;
    if (!alone && !RegExp(r'[.:!?]$').hasMatch(said)) return null;
    final rest = [...all.skip(1)];
    if (rest.firstOrNull case final md.Text next) {
      rest[0] = md.Text(next.text.trimLeft());
    }
    final head = md.Element.text(
      'strong',
      said.replaceFirst(RegExp(r'[.:]$'), ''),
    );
    return (head: head, rest: rest);
  }

  Widget block(md.Node node) {
    if (node is! md.Element) return line([node], look.body);
    final children = node.children ?? const <md.Node>[];
    return switch (node.tag) {
      'h1' || 'h2' => _heading(children, look.large),
      'h3' || 'h4' || 'h5' || 'h6' => _heading(children, look.small),
      'ul' || 'ol' => _list(node),
      'blockquote' => _quote(node),
      'pre' => _fence(node),
      'table' => folded(AnswerTable(this, node)),
      'hr' => Center(
        child: Container(
          width: 40,
          height: 1,
          margin: const EdgeInsets.symmetric(vertical: 8),
          color: look.quiet.withValues(alpha: .5),
        ),
      ),
      _ => line(children, look.body),
    };
  }

  Widget folded(Widget child) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      child,
      PassageFold(_takeOpened(), place: prose.place),
    ],
  );

  List<AnswerSource>? _takeOpened() {
    final found = _opened;
    _opened = null;
    return found;
  }

  Widget line(List<md.Node> nodes, TextStyle style, {bool folds = true}) {
    _before = null;
    final marked = _mark;
    final words = Text.rich(
      TextSpan(style: style, children: glued(spans(nodes, style), style)),
    );
    return folds && _mark > marked ? folded(words) : words;
  }

  Widget _heading(List<md.Node> children, TextStyle style) => Semantics(
    header: true,
    child: line([
      for (final child in children)
        if (child == children.last && child is md.Text)
          md.Text(unwidowed(child.text))
        else
          child,
    ], style),
  );

  Widget _list(md.Element list) {
    final ordered = list.tag == 'ol';
    final first = int.tryParse(list.attributes['start'] ?? '') ?? 1;
    final entries = (list.children ?? const [])
        .whereType<md.Element>()
        .toList();
    final digits = '${first + entries.length - 1}'.length;
    final quiet = look.body.copyWith(color: look.quiet);
    final indent = ordered ? _em * (.75 + digits * .58) : _em * 1.05;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: AnswerType.item,
      children: [
        for (final (i, item) in entries.indexed)
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SizedBox(
                width: indent,
                child: ordered
                    ? Text(
                        '${first + i}.',
                        style: quiet.copyWith(
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                        maxLines: 1,
                        softWrap: false,
                      )
                    : _dot(),
              ),
              Expanded(child: _item(item.children ?? const [])),
            ],
          ),
      ],
    );
  }

  Widget _dot() => SizedBox(
    height: _em * look.body.height!,
    child: Align(
      alignment: AlignmentDirectional.centerStart,
      child: Container(
        width: _em * .28,
        height: _em * .28,
        margin: EdgeInsetsDirectional.only(start: _em * .12),
        decoration: BoxDecoration(shape: BoxShape.circle, color: look.quiet),
      ),
    ),
  );

  Widget _item(List<md.Node> children) {
    final blocks = <Widget>[];
    var inline = <md.Node>[];
    void flush() {
      if (inline.any((n) => n.textContent.trim().isNotEmpty)) {
        blocks.add(line(inline, look.body));
      }
      inline = [];
    }

    for (final child in children) {
      if (child is md.Element && _blocks.contains(child.tag)) {
        flush();
        blocks.add(block(child));
      } else {
        inline.add(child);
      }
    }
    flush();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: AnswerType.item - 2,
      children: blocks,
    );
  }

  static String _plain(String words) => words
      .toLowerCase()
      .replaceAll(RegExp(r'[^\p{L}\p{N}]+', unicode: true), ' ')
      .trim();

  AnswerSource? _from(String said) {
    final wanted = _plain(said);
    if (wanted.length < 8) return null;
    for (final source in prose.sources) {
      final page = [
        source.before,
        source.onPage ?? source.quote,
        source.after,
      ].nonNulls;
      if (_plain(page.join(' ')).contains(wanted)) return source;
    }
    return null;
  }

  Widget _quote(md.Element node) {
    final said = node.textContent.trim();
    final from = _from(said.replaceAll(citationMarks, ''));
    final children = node.children ?? const <md.Node>[];
    if (from == null) {
      return Padding(
        padding: EdgeInsetsDirectional.only(start: _em),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 8,
          children: [
            for (final child in children)
              line(
                child is md.Element ? child.children ?? const [] : [child],
                look.body.copyWith(color: look.quiet),
              ),
          ],
        ),
      );
    }
    final bare = RegExp(r'^["“]').hasMatch(said);
    final mark = _mark++;
    final style = look.quote;
    if (mark == open) _opened = [from];
    _at += visibleLength(node.textContent);
    return folded(
      Padding(
        padding: EdgeInsetsDirectional.only(
          start: _em * .95,
          top: 3,
          bottom: 1,
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Stack(
              clipBehavior: Clip.none,
              children: [
                if (!bare)
                  PositionedDirectional(
                    start: -_em * .52,
                    top: 0,
                    child: ExcludeSemantics(child: Text('“', style: style)),
                  ),
                Text('${typeset(said)}${bare ? '' : '”'}', style: style),
              ],
            ),
            SelectionContainer.disabled(
              child: Press(
                from.label,
                () => toggle(mark),
                ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 36),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Flexible(
                        child: Text(
                          context.words.placeOf(from),
                          style: look.label,
                        ),
                      ),
                      gap(3),
                      WpGlyph(
                        mark == open ? Icons.expand_less : Icons.expand_more,
                        size: 13,
                        color: look.quiet,
                      ),
                    ],
                  ),
                ),
                grow: false,
                radius: 8,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _fence(md.Element node) {
    final code = node.textContent.trimRight();
    final inner = node.children?.firstOrNull;
    final language = inner is md.Element ? inner.attributes['class'] : null;
    if (language == 'language-$mathsFence') {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 4),
        child: Text(
          code,
          textAlign: TextAlign.center,
          style: look.quote.copyWith(fontSize: 21),
        ),
      );
    }
    final rows = chartRows(code, named: language == 'language-chart');
    if (rows != null) return AnswerChart(rows, AnswerType.size);
    return Container(
      decoration: BoxDecoration(
        color: AnswerCard.fillOf(context),
        borderRadius: BorderRadius.circular(UiCorner.card),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 13),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Text(code, style: _code(look.cell)),
      ),
    );
  }

  TextStyle _code(TextStyle style) => type(
    (style.fontSize ?? AnswerType.size) * .96,
    height: style.height ?? 1.4,
    color: style.color ?? look.ink,
    weight: FontWeight.w500,
  ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]);

  List<InlineSpan> spans(List<md.Node> nodes, TextStyle style) => [
    for (final node in nodes)
      if (node is md.Element)
        ..._element(node, style)
      else
        ..._cited(node.textContent, style),
  ];

  Iterable<InlineSpan> _element(md.Element node, TextStyle style) {
    final children = node.children ?? const <md.Node>[];
    return switch (node.tag) {
      'br' => [const TextSpan(text: '\n')],
      'img' => [TextSpan(text: node.attributes['alt'] ?? '')],
      'input' => [
        TextSpan(text: node.attributes.containsKey('checked') ? '☑ ' : '☐ '),
      ],
      'strong' => spans(children, look.strong(style)),
      'em' => spans(children, style.copyWith(fontStyle: FontStyle.italic)),
      'del' => spans(
        children,
        style.copyWith(decoration: TextDecoration.lineThrough),
      ),
      'code' => _words(node.textContent, _code(style), exact: true),
      'a' => _link(node, style),
      _ => spans(children, style),
    };
  }

  Iterable<InlineSpan> _link(md.Element node, TextStyle style) {
    final url = node.attributes['href'] ?? '';
    final said = node.textContent;
    final site = siteOf(url);
    if (!url.startsWith(RegExp('https?://')) || site.isEmpty) {
      return spans(node.children ?? const [], style);
    }
    final bare = said == url || siteOf(said) == site || said == site;
    return [
      if (!bare)
        ...spans(
          node.children ?? const [],
          style.copyWith(
            decoration: TextDecoration.underline,
            decorationColor: look.quiet.withValues(alpha: .7),
            decorationThickness: 1,
          ),
        ),
      ..._pill([
        AnswerSource(kind: SourceKind.web, label: bare ? site : said, url: url),
      ]),
    ];
  }

  double _shade(int start) {
    if (prose.ahead.isInfinite) return 1;
    return ((total - start + prose.ahead) / AnswerProse.trail).clamp(0.0, 1.0);
  }

  Iterable<InlineSpan> _words(
    String words,
    TextStyle style, {
    bool exact = false,
  }) sync* {
    if (words.isEmpty) return;
    final set = exact ? words : typeset(words, before: _before);
    _before = words[words.length - 1];
    final start = _at;
    _at += words.length;
    if (prose.ahead.isInfinite || _shade(start) == 1 && _shade(_at) == 1) {
      yield TextSpan(text: set, style: style);
      return;
    }
    for (final word in RegExp(r'\s*\S+\s*$|\s*\S+|\s+').allMatches(set)) {
      yield TextSpan(
        text: word[0],
        style: style.copyWith(
          color: style.color!.withValues(
            alpha: style.color!.a * _shade(start + word.start),
          ),
        ),
      );
    }
  }

  Iterable<InlineSpan> _pill(List<AnswerSource> group) sync* {
    final mark = _mark++;
    if (mark == open) _opened = group;
    final wide = context.words.markFor(group).length > _shortMark;
    final spaced = _before?.trim().isEmpty ?? true;
    if (wide && !spaced) yield const TextSpan(text: ' ');
    yield MarkSpan(
      wide: wide,
      child: Opacity(
        opacity: _shade(_at),
        child: SourceMark(
          group,
          open: mark == open,
          spaced: wide || spaced,
          run: () => toggle(mark),
        ),
      ),
    );
  }

  WidgetSpan _coming() {
    return MarkSpan(
      child: ExcludeSemantics(
        child: Container(
          width: 38,
          height: 19.5,
          margin: const EdgeInsetsDirectional.only(start: 5, end: 1),
          decoration: ShapeDecoration(
            color: look.ink.withValues(alpha: .1 * _shade(_at)),
            shape: const StadiumBorder(),
          ),
        ),
      ),
    );
  }

  Iterable<InlineSpan> _cited(String words, TextStyle style) sync* {
    var from = 0;
    for (final mark in citationMarks.allMatches(words)) {
      yield* _words(words.substring(from, mark.start), style);
      final groups = markGroups(citedBy(mark[0]!, prose.sources));
      if (groups.isEmpty && prose.arriving) {
        yield _coming();
      }
      for (final group in groups) {
        yield* _pill(group);
      }
      from = mark.end;
    }
    yield* _words(words.substring(from), style);
  }
}

const _shortMark = 9;

const _blocks = {'p', 'ul', 'ol', 'blockquote', 'pre', 'table', 'hr'};

double widest(Iterable<double> sizes) => sizes.fold(0, math.max);
