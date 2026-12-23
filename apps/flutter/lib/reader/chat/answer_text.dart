import 'package:markdown/markdown.dart' as md;
import 'package:material_ui/material_ui.dart';

import '../../domain/answer_chart.dart';
import '../../kit.dart';
import 'answer_chart.dart';

final _citations = RegExp(r'(?:\s?\[\d{1,3}\])+');
final _number = RegExp(r'\d+');

class AnswerText extends StatelessWidget {
  const AnswerText(this.source, this.size, {this.book = false, super.key});
  final String source;
  final double size;
  final bool book;

  @override
  Widget build(BuildContext context) {
    final nodes = md.Document(
      extensionSet: md.ExtensionSet.gitHubFlavored,
      encodeHtml: false,
    ).parse(source);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: size * .7,
      children: [for (final node in nodes) _block(context, node)],
    );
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
      border: Border(
        left: BorderSide(width: 3, color: Tones.of(context).control),
      ),
    ),
    child: Padding(
      padding: EdgeInsets.only(left: size * .8),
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
        ...(part.children ?? const <md.Node>[]).whereType<md.Element>(),
    ];
    final rule = BorderSide(color: Tones.of(context).control);
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Table(
        defaultColumnWidth: const IntrinsicColumnWidth(),
        border: TableBorder(horizontalInside: rule),
        children: [
          for (final row in rows)
            TableRow(
              children: [
                for (final cell
                    in (row.children ?? const []).whereType<md.Element>())
                  Padding(
                    padding: EdgeInsets.fromLTRB(0, size * .4, size, size * .4),
                    child: ConstrainedBox(
                      constraints: BoxConstraints(maxWidth: size * 18),
                      child: _line(
                        context,
                        cell.children ?? const [],
                        _style(context, at: size * .92, bold: cell.tag == 'th'),
                      ),
                    ),
                  ),
              ],
            ),
        ],
      ),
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

const _typewriter = TextStyle(
  fontFamily: 'monospace',
  fontFamilyFallback: ['Menlo', 'Roboto Mono', 'Courier New'],
  fontVariations: [],
);
const _blocks = {'p', 'ul', 'ol', 'blockquote', 'pre', 'table', 'hr'};
