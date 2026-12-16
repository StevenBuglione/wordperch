import 'dart:async';
import 'package:flutter/material.dart';
import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'editor_codec.dart';
import 'paper.dart';

/// One lazily created buffer per opened page. Search, study and plain-text
/// exports can keep observing the same projection while the editor is closed.
class Manuscript extends ChangeNotifier {
  Manuscript(this.projection, {Paper? initial})
    : state = af.EditorState(
        document: editorDocument(initial ?? Paper.text(projection.text)),
      ) {
    _updates = state.transactionStream.listen((change) {
      if (change.$1 == af.TransactionTime.after) {
        _project();
        notifyListeners();
      }
    });
    state.selectionNotifier.addListener(_remember);
    projection.addListener(_outsideEdit);
    _project();
  }
  final TextEditingController projection;
  final af.EditorState state;
  late final StreamSubscription<Object?> _updates;
  bool _sync = false;
  af.Selection? _remembered;
  List<af.Node> get nodes => state.document.root.children;
  Paper get content => Paper(nodes.map(fromNode));
  int get active => (_remembered?.end.path.firstOrNull ?? nodes.length - 1)
      .clamp(0, nodes.length - 1);
  void _remember() {
    if (state.selection != null) _remembered = state.selection;
  }

  void _project() {
    _sync = true;
    try {
      final value = content.plain;
      if (value != projection.text) projection.text = value;
    } finally {
      _sync = false;
    }
  }

  void _outsideEdit() {
    if (_sync || projection.text == content.plain) return;
    final update = content.editProjection(projection.text);
    if (update == null) {
      _project();
    } else {
      replace(update);
    }
  }

  void _seal() {
    final undo = state.undoManager.undoStack;
    if (undo.isNonEmpty) undo.last.seal();
  }

  Future<void> apply(af.Transaction tx, {bool selection = false}) {
    _seal();
    return state.apply(
      tx,
      skipHistoryDebounce: true,
      withUpdateSelection: selection,
    );
  }

  /// UTF-16 offset in the joined paragraph text used by shipping notes.
  int get plainCursor {
    final pos = (state.selection ?? _remembered)?.end;
    if (pos == null || pos.path.length != 1 || pos.path.first >= nodes.length) {
      return -1;
    }
    return nodes
        .take(pos.path.first)
        .fold(pos.offset, (at, n) => at + (n.delta?.length ?? 0) + 1);
  }

  Future<void> replacePlain(String value, int offset) {
    final next = Paper.text(value);
    final lines = value.substring(0, offset).split('\n');
    final tx = state.transaction..deleteNodesAtPath([0], nodes.length);
    tx.insertNodes([nodes.length], editorDocument(next).root.children);
    tx.afterSelection = af.Selection.collapsed(
      af.Position(path: [lines.length - 1], offset: lines.last.length),
    );
    return apply(tx, selection: true);
  }

  Future<void> replace(Paper paper) {
    _remembered = null;
    final tx = state.transaction..deleteNodesAtPath([0], nodes.length);
    tx.insertNodes([nodes.length], editorDocument(paper).root.children);
    return apply(tx);
  }

  Future<void> insert(List<Piece> parts, {int? at, bool focus = false}) {
    final target = (at ?? active + 1).clamp(0, nodes.length);
    final items = parts.map(toNode).toList();
    if (items.isEmpty) return Future.value();
    final tx = state.transaction..insertNodes([target], items);
    if (focus) {
      final i = target + items.length - 1;
      tx.afterSelection = af.Selection.collapsed(
        af.Position(path: [i], offset: items.last.delta?.length ?? 0),
      );
    }
    return apply(tx, selection: focus);
  }

  Future<void> update(int index, Piece part) => apply(
    state.transaction..updateNode(nodes[index], toNode(part).attributes),
  );
  Future<void> surround(int at, List<Piece> before, List<Piece> after) {
    final tx = state.transaction;
    if (after.isNotEmpty) tx.insertNodes([at + 1], after.map(toNode).toList());
    if (before.isNotEmpty) tx.insertNodes([at], before.map(toNode).toList());
    return apply(tx);
  }

  Future<void> removeSet(List<int> positions) {
    if (positions.length == nodes.length) return replace(Paper.text(''));
    final tx = state.transaction;
    for (final index in positions.reversed) {
      tx.deleteNode(nodes[index]);
    }
    _remembered = null;
    return apply(tx);
  }

  Future<void> remove(int i) {
    if (nodes.length == 1) return replace(Paper.text(''));
    _remembered = null;
    return apply(state.transaction..deleteNode(nodes[i]));
  }

  Future<void> move(int i, int distance) {
    final to = i + distance;
    if (to < 0 || to >= nodes.length) return Future.value();
    _remembered = null;
    return apply(state.transaction..moveNode([to > i ? to + 1 : to], nodes[i]));
  }

  void select(int start, int end) {
    state.selection = af.Selection(
      start: af.Position(path: [start]),
      end: af.Position(path: [end], offset: nodes[end].delta?.length ?? 0),
    );
  }

  void caret(int i) {
    state.selection = af.Selection.collapsed(
      af.Position(path: [i], offset: nodes[i].delta?.length ?? 0),
    );
  }

  Future<void> mark(String key) async {
    _seal();
    final selection = state.selection ?? _remembered;
    if (selection == null || selection.isCollapsed) select(active, active);
    await state.toggleAttribute(key, selection: state.selection ?? _remembered);
    _seal();
  }

  Future<void> style(BlockKind kind) {
    final selection =
        state.selection ??
        _remembered ??
        af.Selection.single(path: [active], startOffset: 0);
    return state.formatNode(selection, (n) {
      final old = fromNode(n);
      if (n.delta == null) return n.copyWith();
      return toNode(
        Piece(
          kind,
          content: old.content,
          runs: old.runs,
          children: old.children,
        ),
      );
    });
  }

  void undo() => state.undoManager.undo();
  void redo() => state.undoManager.redo();
  @override
  void dispose() {
    projection.removeListener(_outsideEdit);
    state.selectionNotifier.removeListener(_remember);
    _updates.cancel();
    state.dispose();
    super.dispose();
  }
}
