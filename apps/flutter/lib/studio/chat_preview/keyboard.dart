import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import '../../ui/typography.dart';
import '../../ui/wp_glyph.dart';

class PreviewKeyboard extends StatefulWidget {
  const PreviewKeyboard({required this.paper, super.key});
  static const height = 318.0;
  final bool paper;

  @override
  State<PreviewKeyboard> createState() => _PreviewKeyboardState();
}

class _PreviewKeyboardState extends State<PreviewKeyboard> {
  bool capital = true, numbers = false;

  static const _letters = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
  static const _numbers = ['1234567890', '-/:;()&@"', '.,?!’'];

  EditableTextState? get _editor => FocusManager.instance.primaryFocus?.context
      ?.findAncestorStateOfType<EditableTextState>();

  void put(String added) {
    final editor = _editor;
    if (editor == null) return;
    final value = editor.textEditingValue;
    final range = value.selection.isValid
        ? value.selection
        : TextSelection.collapsed(offset: value.text.length);
    final start = added.isEmpty && range.isCollapsed
        ? (range.start - 1).clamp(0, value.text.length)
        : range.start;
    editor.userUpdateTextEditingValue(
      TextEditingValue(
        text: value.text.replaceRange(start, range.end, added),
        selection: TextSelection.collapsed(offset: start + added.length),
      ),
      SelectionChangedCause.keyboard,
    );
    if (capital && added.trim().isNotEmpty) setState(() => capital = false);
  }

  @override
  Widget build(BuildContext context) {
    final ink = widget.paper ? const Color(0xff111111) : Colors.white;
    final face = widget.paper ? Colors.white : const Color(0xff5c5c60);
    final side = widget.paper
        ? const Color(0xffb5bac3)
        : const Color(0xff3c3c40);
    Widget key(
      Widget child,
      VoidCallback run, {
      int flex = 2,
      bool plain = true,
    }) => Expanded(
      flex: flex,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 3, vertical: 5.5),
        child: Listener(
          behavior: HitTestBehavior.opaque,
          onPointerDown: (_) => run(),
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: plain ? face : side,
              borderRadius: BorderRadius.circular(6),
            ),
            child: Center(child: child),
          ),
        ),
      ),
    );
    Widget label(String value, [double size = 22]) => Text(
      value,
      textScaler: TextScaler.noScaling,
      style: type(size, color: ink, height: 1.1),
    );
    final rows = numbers ? _numbers : _letters;
    return TextFieldTapRegion(
      child: ExcludeSemantics(
        child: ColoredBox(
          color: widget.paper
              ? const Color(0xffd1d4db)
              : const Color(0xff29292c),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(3, 8, 3, 58),
            child: Column(
              children: [
                for (final (i, row) in rows.indexed)
                  Expanded(
                    child: Padding(
                      padding: EdgeInsets.symmetric(
                        horizontal: i == 1 && !numbers ? 19 : 0,
                      ),
                      child: Row(
                        children: [
                          if (i == 2) ...[
                            key(
                              WpGlyph(
                                Icons.arrow_upward,
                                size: 19,
                                color: capital ? phoneTint : ink,
                              ),
                              () => setState(() => capital = !capital),
                              flex: 3,
                              plain: false,
                            ),
                          ],
                          for (final letter in row.characters)
                            key(
                              label(capital ? letter.toUpperCase() : letter),
                              () =>
                                  put(capital ? letter.toUpperCase() : letter),
                            ),
                          if (i == 2)
                            key(
                              WpGlyph(Icons.arrow_back, size: 19, color: ink),
                              () => put(''),
                              flex: 3,
                              plain: false,
                            ),
                        ],
                      ),
                    ),
                  ),
                Expanded(
                  child: Row(
                    children: [
                      key(
                        label(numbers ? 'ABC' : '123', 15),
                        () => setState(() => numbers = !numbers),
                        flex: 5,
                        plain: false,
                      ),
                      key(label('space', 15), () => put(' '), flex: 12),
                      key(
                        label('return', 15),
                        () => put('\n'),
                        flex: 5,
                        plain: false,
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
