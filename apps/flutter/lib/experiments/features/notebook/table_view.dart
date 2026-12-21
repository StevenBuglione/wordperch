import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/editor/paper.dart';
import 'evidence_grid.dart';

class EvidenceTable extends StatefulWidget {
  const EvidenceTable(this.block, this.update, this.undo, {super.key});
  final Piece block;
  final ValueChanged<Piece> update;
  final VoidCallback undo;
  @override
  State<EvidenceTable> createState() => _Table();
}

class _Table extends State<EvidenceTable> {
  late EvidenceGrid grid = EvidenceGrid.read(widget.block);
  final _keys = <(int, int), FocusNode>{};
  int row = 1, col = 0;
  FocusNode focus(int y, int x) => _keys.putIfAbsent(
    (y, x),
    () => FocusNode()
      ..addListener(() {
        if (mounted && _keys[(y, x)]!.hasFocus) {
          row = y;
          col = x;
        }
      }),
  );
  @override
  void didUpdateWidget(EvidenceTable old) {
    super.didUpdateWidget(old);
    if (widget.block.content != grid.block.content) {
      grid = EvidenceGrid.read(widget.block);
      row = row.clamp(0, grid.rows.length - 1);
      col = col.clamp(0, grid.width - 1);
    }
  }

  @override
  void dispose() {
    for (final n in _keys.values) {
      n.dispose();
    }
    super.dispose();
  }

  void set(EvidenceGrid next) {
    if (next == grid) return;
    grid = next;
    widget.update(next.block);
  }

  void tab(bool back) {
    final at = row * grid.width + col + (back ? -1 : 1);
    if (at < 0) {
      FocusScope.of(context).previousFocus();
      return;
    }
    if (at == grid.width * grid.rows.length) set(grid.addRow());
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) focus(at ~/ grid.width, at % grid.width).requestFocus();
    });
  }

  void operations() {
    final y = row, x = col;
    unawaited(
      sheet(
        context,
        'Table · Row ${y + 1}, column ${x + 1}',
        Column(
          children: [
            option(
              context,
              'Insert row below',
              Icons.table_rows,
              () => set(grid.addRow(y + 1)),
            ),
            option(
              context,
              'Add column',
              Icons.view_column_outlined,
              () => set(grid.addColumn(x)),
            ),
            for (final (name, icon, rows, by) in [
              ('Move row up', Icons.arrow_upward, true, -1),
              ('Move row down', Icons.arrow_downward, true, 1),
              ('Move column left', Icons.arrow_back, false, -1),
              ('Move column right', Icons.arrow_forward, false, 1),
            ])
              if (rows
                  ? y > 0 && y + by > 0 && y + by < grid.rows.length
                  : x + by >= 0 && x + by < grid.width)
                option(context, name, icon, () {
                  set(grid.move(rows ? y : x, by, row: rows));
                  if (rows) {
                    row += by;
                  } else {
                    col += by;
                  }
                }),
            if (y != 0 && grid.rows.length > 2)
              option(
                context,
                'Delete row',
                Icons.remove,
                () => set(grid.remove(y, row: true)),
              ),
            if (grid.width > 1)
              option(
                context,
                'Delete column',
                Icons.remove,
                () => set(grid.remove(x, row: false)),
              ),
            option(context, 'Paste rows', Icons.content_paste, () {
              var value = '';
              unawaited(
                sheet(
                  context,
                  'Paste rows',
                  Column(
                    children: [
                      TextField(
                        maxLines: 5,
                        autofocus: true,
                        decoration: const InputDecoration(
                          hintText: 'Separate columns with tabs',
                        ),
                        onChanged: (v) => value = v,
                      ),
                      option(
                        context,
                        'Append',
                        Icons.add,
                        () => set(grid.paste(value)),
                      ),
                    ],
                  ),
                ),
              );
            }),
            option(context, 'Undo', Icons.undo, widget.undo),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, size) {
      final width = (size.maxWidth / grid.width).clamp(144.0, 420.0);
      return Column(
        children: [
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: CallbackShortcuts(
              bindings: {
                const SingleActivator(LogicalKeyboardKey.tab): () => tab(false),
                const SingleActivator(
                  LogicalKeyboardKey.tab,
                  shift: true,
                ): () =>
                    tab(true),
              },
              child: Column(
                children: [
                  for (final (y, line) in grid.rows.indexed)
                    Row(
                      children: [
                        for (final (x, value) in line.indexed)
                          SizedBox(
                            width: width,
                            child: _TableCell(
                              value,
                              focus(y, x),
                              'Row ${y + 1}, column ${x + 1}',
                              y == 0,
                              (v) => set(grid.cell(y, x, v)),
                            ),
                          ),
                      ],
                    ),
                ],
              ),
            ),
          ),
          Row(
            children: [
              Expanded(
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: action(
                    'Add row',
                    Icons.add,
                    () => set(grid.addRow()),
                    flat: true,
                  ),
                ),
              ),
              circle(
                'Table controls',
                Icons.grid_view_outlined,
                operations,
                flat: true,
              ),
            ],
          ),
        ],
      );
    },
  );
}

class _TableCell extends StatefulWidget {
  const _TableCell(
    this.value,
    this.focus,
    this.label,
    this.header,
    this.change,
  );
  final String value, label;
  final bool header;
  final FocusNode focus;
  final ValueChanged<String> change;
  @override
  State<_TableCell> createState() => _Cell();
}

class _Cell extends State<_TableCell> {
  late final edit = TextEditingController(text: widget.value);
  @override
  void didUpdateWidget(_TableCell old) {
    super.didUpdateWidget(old);
    if (widget.value != edit.text) edit.text = widget.value;
  }

  @override
  void dispose() {
    edit.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    label: widget.label,
    child: TextField(
      focusNode: widget.focus,
      controller: edit,
      onChanged: widget.change,
      maxLines: 3,
      minLines: 1,
      style: type(15, bold: widget.header),
      decoration: InputDecoration(
        isDense: true,
        contentPadding: const EdgeInsets.all(12),
        filled: widget.header,
        fillColor: glass,
        enabledBorder: const OutlineInputBorder(
          borderRadius: BorderRadius.zero,
          borderSide: BorderSide(color: glass),
        ),
        focusedBorder: const OutlineInputBorder(
          borderRadius: BorderRadius.zero,
          borderSide: BorderSide(color: gold),
        ),
      ),
    ),
  );
}
