import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/field.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';
import '../../speech_prompt.dart';

class CouchKeyboard extends StatefulWidget {
  const CouchKeyboard(this.input, this.change, {super.key});
  final TextEditingController input;
  final ValueChanged<String> change;

  static const width = 548.0;

  @override
  State<CouchKeyboard> createState() => CouchKeyboardState();
}

class CouchKeyboardState extends State<CouchKeyboard> {
  final _group = FocusNode(
    debugLabel: 'Letters',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final field = FocusNode(debugLabel: 'Search field');
  FocusNode? _last;
  bool _digits = false;

  static const _letters = ['abcdef', 'ghijkl', 'mnopqr', 'stuvwx', "yz'-&"];
  static const _numbers = ['123456', '7890.,', '!?:;()', '/+#@%"', '€\$*=_'];
  static const _gap = 10.0, _tall = 72.0;

  @override
  void dispose() {
    _group.dispose();
    field.dispose();
    super.dispose();
  }

  String get _text => widget.input.text;

  List<FocusNode> get _keys => [
    for (final node in _group.traversalDescendants)
      if (node.canRequestFocus && node.context != null) node,
  ];

  void enter() {
    final keys = _keys;
    if (keys.isEmpty) return;
    (keys.contains(_last) ? _last! : keys.first).requestFocus();
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    final key = event.logicalKey;
    if (!CouchKeys.sideways(key) && !CouchKeys.upright(key)) {
      return KeyEventResult.ignored;
    }
    final now = FocusManager.instance.primaryFocus;
    if (now == null) return KeyEventResult.ignored;
    _last = now;
    final from = now.rect;
    final next = CouchKeys.sideways(key)
        ? _beside(from, right: key == LogicalKeyboardKey.arrowRight)
        : _beyond(from, down: key == LogicalKeyboardKey.arrowDown);
    if (next != null) {
      next.requestFocus();
      return KeyEventResult.handled;
    }
    final outward =
        key == LogicalKeyboardKey.arrowUp ||
        key == LogicalKeyboardKey.arrowRight;
    return outward ? KeyEventResult.ignored : KeyEventResult.handled;
  }

  FocusNode? _beside(Rect from, {required bool right}) {
    final row = [
      for (final node in _keys)
        if ((node.rect.center.dy - from.center.dy).abs() < _tall / 2)
          if (right
              ? node.rect.center.dx > from.center.dx + 1
              : node.rect.center.dx < from.center.dx - 1)
            node,
    ]..sort((a, b) => a.rect.center.dx.compareTo(b.rect.center.dx));
    return right ? row.firstOrNull : row.lastOrNull;
  }

  FocusNode? _beyond(Rect from, {required bool down}) {
    double away(FocusNode node) =>
        (node.rect.center.dy - from.center.dy) * (down ? 1 : -1);
    final ahead = _keys.where((node) => away(node) > _tall / 2).toList();
    if (ahead.isEmpty) return null;
    final near = ahead.map(away).reduce((a, b) => a < b ? a : b);
    final row = ahead.where((node) => away(node) < near + _tall / 2).toList()
      ..sort(
        (a, b) => (a.rect.center.dx - from.center.dx).abs().compareTo(
          (b.rect.center.dx - from.center.dx).abs(),
        ),
      );
    return row.first;
  }

  Widget _cap(
    String name,
    VoidCallback run, {
    IconData? icon,
    bool first = false,
    int flex = 1,
    double size = 33,
  }) => Expanded(
    flex: flex,
    child: Press(
      name,
      run,
      Builder(
        builder: (context) {
          final ink = Tones.of(context).ink;
          return Container(
            height: _tall,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: Standing.of(context) ? null : ink.withValues(alpha: .09),
              borderRadius: BorderRadius.circular(18),
            ),
            child: icon == null
                ? text(name, size, weight: FontWeight.w500, lines: 1)
                : WpGlyph(icon, size: 30, color: ink),
          );
        },
      ),
      first: first,
      radius: 18,
    ),
  );

  Widget _row(List<Widget> children) => Row(spacing: _gap, children: children);

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final rows = _digits ? _numbers : _letters;
    return Focus(
      focusNode: _group,
      includeSemantics: false,
      onKeyEvent: _key,
      child: SizedBox(
        width: CouchKeyboard.width,
        child: Column(
          spacing: _gap,
          children: [
            CouchField(
              widget.input,
              field,
              hint: words.tvSearchHint,
              icon: Icons.search,
              change: widget.change,
            ),
            gap(6),
            _row([
              _cap(words.tvSearchSpace, () {
                if (_text.isNotEmpty && !_text.endsWith(' ')) {
                  widget.change('$_text ');
                }
              }, size: 25),
              _cap(words.tvSearchDelete, () {
                if (_text.isNotEmpty) {
                  widget.change(_text.characters.skipLast(1).toString());
                }
              }, icon: Icons.backspace_outlined),
              _cap(
                words.tvSearchClear,
                () => widget.change(''),
                icon: Icons.close,
              ),
              SpeechPrompt(words.tvSearchVoice, widget.change, tv: true),
            ]),
            for (final (i, row) in rows.indexed)
              _row([
                for (final letter in row.characters)
                  _cap(
                    letter,
                    () => widget.change('$_text$letter'),
                    first: i == 0 && letter == row[0],
                  ),
                if (i == rows.length - 1)
                  _cap(
                    _digits ? 'abc' : '123',
                    () => setState(() => _digits = !_digits),
                    size: 27,
                  ),
              ]),
          ],
        ),
      ),
    );
  }
}
