import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/music/picker.dart';
import '../../reader/phone_book_panel.dart';

const musicScenes = {'music', 'musicBook', 'musicFolders'};

const _rows = {'Different music for some chapters'};

const _paths = <String, List<String>>{
  'reading': [],
  'card': ['More', 'Music'],
  'speaker': ['More', 'Music'],
  'bare': ['More', 'Music'],
  'gone': ['More', 'Music'],
  'places': ['More', 'Music', 'Playing on, Kitchen'],
  'picker': ['More', 'Music', 'Choose other music'],
  'search': ['More', 'Music', 'Choose other music', '?harb'],
  'nothing': ['More', 'Music', 'Choose other music', '?zither'],
  'album': [
    'More',
    'Music',
    'Choose other music',
    'Paper Lanterns, The Quiet Hours',
  ],
  'chapters': [
    'More',
    'Music',
    'Choose other music',
    'Different music for some chapters',
  ],
  'select': [
    'More',
    'Music',
    'Choose other music',
    'Different music for some chapters',
    'Select',
    'High water',
    'The far bank',
    'Lamps out',
  ],
  'choose': ['More', 'Music while you read'],
  'emptyReader': ['More', 'Music while you read'],
  'emptyOwner': ['More', 'Music while you read'],
};

Element? _find(Element root, bool Function(Widget widget) wanted) {
  Element? found;
  void visit(Element node) {
    if (wanted(node.widget)) found = node;
    node.visitChildElements(visit);
  }

  visit(root);
  return found;
}

Future<Element> _wait(Element root, bool Function(Widget widget) wanted) async {
  for (var tries = 0; tries < 100; tries++) {
    if (root.mounted) {
      if (_find(root, wanted) case final found?) return found;
    }
    await Future<void>.delayed(const Duration(milliseconds: 60));
  }
  throw StateError('The sample page did not open');
}

bool _named(Widget widget, String name) => switch (widget) {
  Press() => widget.name == name || widget.name.startsWith('$name, '),
  Semantics() =>
    widget.properties.button == true && widget.properties.label == name,
  _ => false,
};

Future<void> _press(Element root, String name) async {
  await _wait(root, (widget) => _named(widget, name));
  await Future<void>.delayed(const Duration(milliseconds: 460));
  final found = await _wait(root, (widget) => _named(widget, name));
  switch (found.widget) {
    case final Press press:
      press.run();
    case final Semantics semantics:
      semantics.properties.onTap?.call();
  }
}

Future<void> showMusic(Element root, String scene, String? step) async {
  if (scene == 'musicFolders') {
    await _open(root, 'Music');
    if (step == 'add') {
      await _open(root, 'Add a folder');
      await _open(root, 'Radio recordings');
    }
    return;
  }
  if (scene == 'musicBook') {
    final found = await _wait(root, (widget) => widget is PhoneBookTools);
    await Future<void>.delayed(const Duration(milliseconds: 700));
    (found.widget as PhoneBookTools).info();
    return;
  }
  for (final name in _paths[step ?? 'card'] ?? const <String>[]) {
    if (!name.startsWith('?')) {
      await (_rows.contains(name) ? _open : _press)(root, name);
      continue;
    }
    final picker = await _wait(root, (widget) => widget is MusicPicker);
    final field = _find(picker, (widget) => widget is TextField);
    (field?.widget as TextField?)?.controller?.text = name.substring(1);
  }
}

Future<void> _open(Element root, String name) async {
  final row = await _wait(
    root,
    (widget) => widget is Text && widget.data == name,
  );
  await Future<void>.delayed(const Duration(milliseconds: 460));
  if (!row.mounted) return;
  row.visitAncestorElements((node) {
    if (node.widget case InkWell(:final onTap?)) {
      onTap();
      return false;
    }
    return true;
  });
}
