import 'dart:math' as math;

import 'package:markdown/markdown.dart' as md;
import 'package:material_ui/material_ui.dart';

import '../../domain/answer_chart.dart';
import '../../domain/answer_table.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import 'answer_chart.dart';

final _citations = RegExp(r'(?:\s?\[\d{1,3}\])+');
final _number = RegExp(r'\d+');

class AnswerText extends StatelessWidget {
  const AnswerText(
    this.source,
    this.size, {
    this.book = false,
    this.arriving = false,
    super.key,
  });
  final String source;
  final double size;
  final bool book, arriving;

  @override
  Widget build(BuildContext context) {
    final nodes = md.Document(
      extensionSet: md.ExtensionSet.gitHubFlavored,
      encodeHtml: false,
    ).parse(arriving ? settledAnswer(source) : source);
    final blocks = Builder(
      builder: (context) => Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: size * .7,
        children: [for (final node in nodes) _block(context, node)],
      ),
    );
    return readsRightToLeft(source)
        ? Directionality(textDirection: TextDirection.rtl, child: blocks)
        : blocks;
  }

  TextStyle _style(BuildContext context, {double? at, bool bold = false}) {
    final tones = Tones.of(context);
    return type(
      at ?? size,
      book: book,
      bold: bold || MediaQuery.maybeOf(context)?.boldText == true,
      optical: tones == Tones.phoneDark,
      height: book ? 1.48 : 1.45,
      color: tones.ink,
    );
  }

  Widget _line(BuildContext context, List<md.Node> nodes, TextStyle style) =>
      Text.rich(
        TextSpan(style: style, children: _spans(context, nodes, style)),
      );

  Widget _block(BuildContext context, md.Node node) {
    final style = _style(context);
    if (node is! md.Element) {
      return _line(context, [node], style);
    }
    final children = node.children ?? const <md.Node>[];
    return switch (node.tag) {
      'h1' || 'h2' => _heading(context, children, size * 1.25),
      'h3' || 'h4' || 'h5' || 'h6' => _heading(context, children, size * 1.08),
      'ul' || 'ol' => _list(context, node),
      'blockquote' => _quote(context, children),
      'pre' => _fence(context, node),
      'table' => _table(context, node),
      'hr' => Divider(height: size, color: Tones.of(context).control),
      _ => _line(context, children, style),
    };
  }

  Widget _heading(BuildContext context, List<md.Node> children, double at) =>
      Semantics(
        header: true,
        child: _line(context, children, _style(context, at: at, bold: true)),
      );

  Widget _list(BuildContext context, md.Element list) {
    final ordered = list.tag == 'ol';
    final first = int.tryParse(list.attributes['start'] ?? '') ?? 1;
    final style = _style(context);
    final entries = (list.children ?? const []).whereType<md.Element>();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: size * .4,
      children: [
        for (final (i, item) in entries.indexed)
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: size * .5,
            children: [
              ConstrainedBox(
                constraints: BoxConstraints(minWidth: size * .7),
                child: Text(
                  ordered ? '${first + i}.' : '•',
                  style: style.copyWith(color: Tones.of(context).secondary),
                ),
              ),
              Expanded(child: _item(context, item.children ?? const [])),
            ],
          ),
      ],
    );
  }

  Widget _item(BuildContext context, List<md.Node> children) {
    final blocks = <Widget>[];
    var inline = <md.Node>[];
    void flush() {
      if (inline.isEmpty) return;
      blocks.add(_line(context, inline, _style(context)));
      inline = [];
    }

    for (final child in children) {
      if (child is md.Element && _blocks.contains(child.tag)) {
        flush();
        blocks.add(_block(context, child));
      } else {
        inline.add(child);
      }
    }
    flush();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: size * .4,
      children: blocks,
    );
  }

  Widget _quote(BuildContext context, List<md.Node> children) => DecoratedBox(
    decoration: BoxDecoration(
      border: BorderDirectional(
        start: BorderSide(width: 3, color: Tones.of(context).control),
      ),
    ),
    child: Padding(
      padding: EdgeInsetsDirectional.only(start: size * .8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: size * .5,
        children: [for (final child in children) _block(context, child)],
      ),
    ),
  );

  Widget _fence(BuildContext context, md.Element node) {
    final code = node.textContent.trimRight();
    final inner = node.children?.firstOrNull;
    final language = inner is md.Element ? inner.attributes['class'] : null;
    final rows = chartRows(code, named: language == 'language-chart');
    return rows == null ? _code(context, code) : AnswerChart(rows, size);
  }

  Widget _code(BuildContext context, String code) => Container(
    decoration: pane(radius: 12, fill: Tones.of(context).surface(context)),
    padding: EdgeInsets.all(size * .7),
    child: SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Text(
        code,
        style: _style(context, at: size * .85).merge(_typewriter),
      ),
    ),
  );

  Widget _table(BuildContext context, md.Element table) {
    final rows = [
      for (final part in (table.children ?? const []).whereType<md.Element>())
        for (final row in (part.children ?? const []).whereType<md.Element>())
          [...(row.children ?? const <md.Node>[]).whereType<md.Element>()],
    ];
    if (rows.isEmpty) return const SizedBox.shrink();
    if (!displayOf(context).mobile) {
      return SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: _grid(context, rows, widest: size * 18),
      );
    }
    return LayoutBuilder(
      builder: (context, box) =>
          rows.length < 2 || _fits(context, rows, box.maxWidth)
          ? _grid(context, rows, widest: double.infinity)
          : _reshaped(context, rows.first, rows.sublist(1)),
    );
  }

  TextStyle _cell(BuildContext context, md.Element cell) =>
      _style(context, at: size * .92, bold: cell.tag == 'th');

  bool _fits(BuildContext context, List<List<md.Element>> rows, double room) {
    double width(md.Element cell) {
      final style = _cell(context, cell);
      final painter = TextPainter(
        text: TextSpan(
          style: style,
          children: _spans(context, cell.children ?? const [], style),
        ),
        textDirection: Directionality.of(context),
        textScaler: MediaQuery.textScalerOf(context),
      )..layout();
      final width = painter.width;
      painter.dispose();
      return width.ceilToDouble() + 1;
    }

    final widths = <double>[];
    for (final row in rows.take(2)) {
      for (final (column, cell) in row.indexed) {
        if (column == widths.length) widths.add(0);
        widths[column] = math.max(widths[column], width(cell));
      }
    }
    return tableFits(widths, gap: size, room: room);
  }

  Widget _grid(
    BuildContext context,
    List<List<md.Element>> rows, {
    required double widest,
  }) => Table(
    defaultColumnWidth: widest.isInfinite
        ? _SharedColumn(rows.first.length)
        : const IntrinsicColumnWidth(),
    border: TableBorder(
      horizontalInside: BorderSide(color: Tones.of(context).control),
    ),
    children: [
      for (final row in rows)
        TableRow(
          children: [
            for (final (column, cell) in row.indexed)
              Padding(
                padding: EdgeInsetsDirectional.fromSTEB(
                  0,
                  size * .4,
                  column == row.length - 1 && widest.isInfinite ? 0 : size,
                  size * .4,
                ),
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: widest),
                  child: _line(
                    context,
                    cell.children ?? const [],
                    _cell(context, cell),
                  ),
                ),
              ),
          ],
        ),
    ],
  );

  Widget _reshaped(
    BuildContext context,
    List<md.Element> heads,
    List<List<md.Element>> rows,
  ) {
    final groups = readableTable(heads, rows, (cell) => cell.textContent);
    final labelled = heads.length > 2;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, group) in groups.indexed) ...[
          if (i > 0)
            Divider(height: size * 1.5, color: Tones.of(context).control),
          if (group.name case final name?)
            _heading(context, name.children ?? const [], size),
          for (final (n, entry) in group.entries.indexed)
            Padding(
              padding: EdgeInsets.only(
                top: n > 0
                    ? size * .6
                    : group.name == null
                    ? 0
                    : size * .15,
              ),
              child: _entry(context, entry, labelled: labelled),
            ),
        ],
      ],
    );
  }

  Widget _entry(
    BuildContext context,
    List<TableLine<md.Element>> entry, {
    required bool labelled,
  }) {
    final style = _style(context);
    final quiet = style.copyWith(color: Tones.of(context).secondary);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: size * .15,
      children: [
        for (final (:label, :value) in entry)
          Text.rich(
            TextSpan(
              style: style,
              children: [
                if (label != null)
                  TextSpan(
                    text: labelled ? '${label.textContent.trim()}  ' : '',
                    semanticsLabel: '${label.textContent.trim()}: ',
                    style: quiet,
                  ),
                ..._spans(context, value.children ?? const [], style),
              ],
            ),
          ),
      ],
    );
  }

  List<InlineSpan> _spans(
    BuildContext context,
    List<md.Node> nodes,
    TextStyle style,
  ) => [
    for (final node in nodes)
      if (node is md.Element)
        switch (node.tag) {
          'br' => const TextSpan(text: '\n'),
          'img' => TextSpan(text: node.attributes['alt'] ?? ''),
          'input' => TextSpan(
            text: node.attributes.containsKey('checked') ? '☑ ' : '☐ ',
          ),
          _ => TextSpan(
            style: _marked(node.tag, style),
            children: _spans(
              context,
              node.children ?? const [],
              _marked(node.tag, style),
            ),
          ),
        }
      else
        ..._cited(context, node.textContent, style),
  ];

  TextStyle _marked(String tag, TextStyle style) => switch (tag) {
    'strong' => type(
      style.fontSize ?? size,
      book: book,
      bold: true,
      height: style.height ?? 1.45,
      color: style.color ?? white,
    ).copyWith(fontStyle: style.fontStyle),
    'em' => style.copyWith(fontStyle: FontStyle.italic),
    'del' => style.copyWith(decoration: TextDecoration.lineThrough),
    'code' => style.merge(_typewriter),
    _ => style,
  };

  Iterable<InlineSpan> _cited(
    BuildContext context,
    String line,
    TextStyle style,
  ) sync* {
    var from = 0;
    for (final mark in _citations.allMatches(line)) {
      final sources = [for (final n in _number.allMatches(mark[0]!)) n[0]!];
      yield TextSpan(text: line.substring(from, mark.start));
      yield TextSpan(
        text: '\u202F${sources.join(',\u202F')}',
        semanticsLabel: ', source ${sources.join(', ')}',
        style: style.copyWith(
          fontSize: (style.fontSize ?? size) * .68,
          color: Tones.of(context).secondary,
        ),
      );
      from = mark.end;
    }
    yield TextSpan(text: line.substring(from));
  }
}

class _SharedColumn extends IntrinsicColumnWidth {
  const _SharedColumn(this.columns);
  final int columns;

  @override
  double minIntrinsicWidth(Iterable<RenderBox> cells, double containerWidth) =>
      math.min(
        super.minIntrinsicWidth(cells, containerWidth),
        containerWidth / columns,
      );
}

const _typewriter = TextStyle(
  fontFamily: 'monospace',
  fontFamilyFallback: ['Menlo', 'Roboto Mono', 'Courier New'],
  fontVariations: [],
);
const _blocks = {'p', 'ul', 'ol', 'blockquote', 'pre', 'table', 'hr'};
