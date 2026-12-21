import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/editor/paper.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'references.dart';

class ResearchView extends StatefulWidget {
  const ResearchView(this.piece, this.update, this.open, {super.key});
  final Piece piece;
  final ValueChanged<Piece> update;
  final ValueChanged<String> open;
  @override
  State<ResearchView> createState() => _ResearchView();
}

class _ResearchView extends State<ResearchView> {
  int focus = 0;
  void edit(ResearchMap model) {
    unawaited(
      sheet(context, 'Edit connections', _Connections(model, widget.update)),
    );
  }

  void annotate(ResearchMap model, {bool title = false}) {
    final item = model.sources[focus];
    var value = title ? model.title : item['annotation'] as String? ?? '';
    unawaited(
      sheet(
        context,
        title ? 'Title' : 'Add a thought',
        Column(
          children: [
            TextFormField(
              initialValue: value,
              autofocus: true,
              maxLines: title ? 1 : 4,
              onChanged: (v) => value = v,
            ),
            option(context, 'Save', Icons.check, () {
              if (title) {
                if (value.trim().isNotEmpty) model.title = value.trim();
              } else {
                item['annotation'] = value;
              }
              widget.update(model.block);
            }),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final model = ResearchMap.read(widget.piece);
    final sources = model.sources;
    if (sources.isEmpty) return text('No sources', 16);
    if (focus >= sources.length) focus = 0;
    final selected = sources[focus];
    final modes = Wrap(
      children: [
        for (final mode in VisualMode.values)
          action(
            mode.label,
            null,
            () {
              model.mode = mode;
              widget.update(model.block);
            },
            size: 40,
            flat: model.mode != mode,
            tint: model.mode == mode ? gold : white,
          ),
      ],
    );
    final list = Column(
      children: [
        for (final (i, source) in sources.indexed)
          Press(
            'Inspect ${source["name"]}',
            () => setState(() => focus = i),
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 9),
              child: Row(
                children: [
                  if (model.mode == VisualMode.map)
                    text('${i + 1}', 16, color: gold)
                  else
                    Jacket(source['book'] as int, 31),
                  gap(10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (model.mode == VisualMode.timeline)
                          text(
                            'Chapter ${source["chapter"]}',
                            14,
                            color: muted,
                          ),
                        text(
                          source['name'] as String,
                          17,
                          color: i == focus ? gold : white,
                        ),
                        if (model.mode == VisualMode.map)
                          for (final e in model.edges.where((e) => e.$1 == i))
                            text('→ ${e.$2 + 1}   ${e.$3}', 14, color: muted),
                        if (source['annotation'] != null)
                          text(source['annotation'] as String, 16),
                      ],
                    ),
                  ),
                  const WpGlyph(Icons.chevron_right, color: muted),
                ],
              ),
            ),
          ),
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(child: text(model.title, 22, book: true)),
            circle(
              'Rename visual',
              Icons.title,
              () => annotate(model, title: true),
              flat: true,
            ),
          ],
        ),
        modes,
        if (model.mode == VisualMode.map) ...[
          LayoutBuilder(
            builder: (c, box) {
              final map = Center(
                child: SizedBox.square(
                  dimension: math.min(box.maxWidth, 254),
                  child: _Map(model, focus, (i) => setState(() => focus = i)),
                ),
              );
              return box.maxWidth > 540
                  ? Row(
                      children: [
                        Expanded(child: map),
                        Expanded(child: list),
                      ],
                    )
                  : Column(children: [map, list]);
            },
          ),
          Align(
            alignment: Alignment.centerLeft,
            child: action(
              'Edit connections',
              Icons.hub_outlined,
              () => edit(model),
              flat: true,
            ),
          ),
        ] else
          list,
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 5),
          decoration: const BoxDecoration(
            border: Border(left: BorderSide(width: 2, color: gold)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                'Chapter ${selected["chapter"]} · ${books[selected["book"] as int].title}',
                14,
                color: gold,
              ),
              gap(7),
              text(selected['excerpt'] as String, 19, book: true, height: 1.38),
            ],
          ),
        ),
        Wrap(
          children: [
            action(
              'Open source',
              Icons.open_in_new,
              () => widget.open(selected['id'] as String),
              flat: true,
            ),
            action(
              'Annotate',
              Icons.edit_outlined,
              () => annotate(model),
              flat: true,
            ),
          ],
        ),
      ],
    );
  }
}

Offset _point(int i, int count, double width) {
  final theta = 2 * math.pi * i / count - math.pi / 2;
  return Offset(width / 2, width / 2) +
      Offset.fromDirection(theta, width / 2 - 26);
}

class _Map extends StatelessWidget {
  const _Map(this.model, this.selected, this.onSelect);
  final ResearchMap model;
  final int selected;
  final ValueChanged<int> onSelect;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, b) {
      final n = model.sources.length;
      return CustomPaint(
        painter: _Lines(model, selected),
        child: Stack(
          children: [
            for (int i = 0; i < n; i++)
              Positioned.fromRect(
                rect: Rect.fromCenter(
                  center: _point(i, n, b.maxWidth),
                  width: 44,
                  height: 44,
                ),
                child: Press(
                  'Select source ${i + 1}',
                  () => onSelect(i),
                  Container(
                    decoration: pane(
                      fill: selected == i ? gold : const Color(0xff27282b),
                    ),
                    alignment: Alignment.center,
                    child: text(
                      '${i + 1}',
                      16,
                      color: selected == i ? base : white,
                    ),
                  ),
                ),
              ),
          ],
        ),
      );
    },
  );
}

class _Lines extends CustomPainter {
  _Lines(this.model, this.selected);
  final ResearchMap model;
  final int selected;
  @override
  void paint(Canvas canvas, Size size) {
    final n = model.sources.length;
    for (final (from, to, _) in model.edges) {
      canvas.drawLine(
        _point(from, n, size.width),
        _point(to, n, size.width),
        Paint()
          ..color = from == selected || to == selected ? gold : muted
          ..strokeWidth = 1.4,
      );
    }
  }

  @override
  bool shouldRepaint(_Lines old) =>
      selected != old.selected || model != old.model;
}

class _Connections extends StatefulWidget {
  const _Connections(this.model, this.update);
  final ResearchMap model;
  final ValueChanged<Piece> update;
  @override
  State<_Connections> createState() => _EditConnections();
}

class _EditConnections extends State<_Connections> {
  int from = 0, to = 1;
  String relation = '', error = '';
  void apply() {
    widget.update(widget.model.block);
    setState(() => error = '');
  }

  @override
  Widget build(BuildContext context) {
    final m = widget.model;
    final s = context.read<AppNavigation>().data;
    Widget choice(int v, ValueChanged<int> change) => DropdownButton<int>(
      value: v,
      isExpanded: true,
      items: [
        for (final (i, source) in m.sources.indexed)
          DropdownMenuItem(
            value: i,
            child: text(source['name'] as String, 16, lines: 1),
          ),
      ],
      onChanged: (i) {
        if (i != null) setState(() => change(i));
      },
    );
    return Column(
      children: [
        for (final (i, e) in m.edges.indexed)
          Row(
            children: [
              Expanded(
                child: text(
                  '${m.sources[e.$1]["name"]} · ${e.$3} → ${m.sources[e.$2]["name"]}',
                  16,
                ),
              ),
              circle('Remove edge ${i + 1}', Icons.remove, () {
                m.edges.removeAt(i);
                apply();
              }, flat: true),
            ],
          ),
        choice(from, (i) => from = i),
        TextField(
          onChanged: (v) => relation = v,
          decoration: const InputDecoration(
            labelText: 'How are they connected?',
          ),
        ),
        choice(to, (i) => to = i),
        if (error.isNotEmpty) text(error, 15, color: gold),
        action('Connect', Icons.link, () {
          if (m.connect(from, to, relation)) {
            apply();
          } else {
            setState(
              () => error = 'Use two different sources and a new label.',
            );
          }
        }),
        action(
          'Add a source',
          Icons.add,
          () => sheet(
            context,
            'Choose source',
            Column(
              children: [
                for (final n in s.notes.where(
                  (n) =>
                      !n.dismissed &&
                      n != s.selected &&
                      !m.sources.any((e) => e['id'] == n.id),
                ))
                  option(context, n.name, Icons.menu_book, () {
                    m.include(n);
                    apply();
                  }),
              ],
            ),
          ),
          flat: true,
        ),
        action(
          'Done',
          Icons.check,
          () => Navigator.pop(context),
          primary: true,
        ),
      ],
    );
  }
}
