import 'package:collection/collection.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../speech_prompt.dart';

class TvKeyboard extends StatefulWidget {
  const TvKeyboard(this.input, this.titles, this.change, {super.key});
  final TextEditingController input;
  final List<CatalogBook> titles;
  final ValueChanged<String> change;
  @override
  State<TvKeyboard> createState() => _Keyboard();
}

class _Keyboard extends State<TvKeyboard> {
  static const numbers = ['123456', '7890.,', '!?:;()', '/+#@%'];
  final initial = FocusNode(debugLabel: 'First search letter');
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted &&
          TickerMode.valuesOf(context).enabled &&
          ModalRoute.isCurrentOf(context) != false) {
        initial.requestFocus();
      }
    });
  }

  @override
  void dispose() {
    initial.dispose();
    super.dispose();
  }

  bool digits = false;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final s = (box.maxWidth / 580).clamp(.5, 1.3);
      final w = context.words;
      return ValueListenableBuilder(
        valueListenable: widget.input,
        builder: (context, value, _) {
          final q = value.text;
          final typed = q.trim().toLowerCase();
          final authors = widget.titles
              .map((b) => b.author?.toLowerCase())
              .nonNulls
              .toSet();
          final names = typed.isEmpty
              ? <String>{}
              : {
                  ...authors,
                  ...widget.titles.map((b) => b.title.toLowerCase()),
                };
          final suggestions = [
            ...names.where((n) => n.startsWith(typed)),
            ...names.where(
              (n) => !n.startsWith(typed) && n.contains(' $typed'),
            ),
          ].take(3);
          final rows = digits
              ? numbers
              : [
                  for (final row
                      in '${w.keyboardLetters}\'-&'.characters
                          .take(29)
                          .slices(6))
                    row.join(),
                ];
          Widget key(
            String label,
            VoidCallback press, {
            bool first = false,
            bool small = false,
            IconData? icon,
          }) => Expanded(
            child: _Key(
              label,
              press,
              s,
              focus: first ? initial : null,
              small: small,
              icon: icon,
            ),
          );
          return SingleChildScrollView(
            child: Column(
              spacing: 10 * s,
              children: [
                TextField(
                  controller: widget.input,
                  keyboardType: TextInputType.none,
                  onChanged: widget.change,
                  style: type(32 * s, bold: q.isNotEmpty),
                  decoration: InputDecoration(
                    prefixIcon: WpGlyph(Icons.search, size: 30 * s),
                    hintText: w.tvSearchHint,
                    hintStyle: type(28 * s, color: muted),
                    filled: true,
                    fillColor: glass,
                    border: OutlineInputBorder(
                      borderSide: BorderSide.none,
                      borderRadius: BorderRadius.circular(s * 22),
                    ),
                  ),
                ),

                gap(2 * s),
                Row(
                  spacing: 10 * s,
                  children: [
                    key(w.tvSearchSpace, () {
                      if (q.isNotEmpty && !q.endsWith(' ')) {
                        widget.change('$q ');
                      }
                    }, icon: Icons.remove),
                    key(w.tvSearchDelete, () {
                      if (q.isNotEmpty) {
                        widget.change(q.characters.skipLast(1).toString());
                      }
                    }, icon: Icons.arrow_back),
                    key(
                      w.tvSearchClear,
                      () => widget.change(''),
                      icon: Icons.close,
                    ),
                    SpeechPrompt(w.tvSearchVoice, widget.change, tv: true),
                  ],
                ),
                for (final row in rows)
                  Row(
                    spacing: 10 * s,
                    children: [
                      for (final letter in row.split(''))
                        key(
                          letter,
                          () => widget.change(q + letter),
                          first: letter == rows.first[0],
                        ),
                      if (row == rows.last)
                        key(
                          digits ? 'abc' : '123',
                          () => setState(() => digits = !digits),
                          small: true,
                        ),
                    ],
                  ),
                for (final name in suggestions)
                  _Suggestion(
                    name,
                    typed,
                    authors.contains(name),
                    s,
                    () => widget.change(name),
                  ),
              ],
            ),
          );
        },
      );
    },
  );
}

class _Key extends StatelessWidget {
  const _Key(
    this.label,
    this.press,
    this.scale, {
    this.focus,
    this.small = false,
    this.icon,
  });
  final String label;
  final VoidCallback press;
  final double scale;
  final FocusNode? focus;
  final bool small;
  final IconData? icon;
  @override
  Widget build(BuildContext context) {
    final function = icon != null;
    return SizedBox(
      height: (function ? 68 : 76) * scale,
      child: TextButton(
        focusNode: focus,
        onPressed: press,
        style: ButtonStyle(
          shape: WidgetStatePropertyAll(
            RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(16 * scale),
            ),
          ),
          minimumSize: const WidgetStatePropertyAll(Size.zero),
          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          padding: WidgetStatePropertyAll(
            EdgeInsets.symmetric(horizontal: 6 * scale),
          ),
          foregroundColor: WidgetStateProperty.resolveWith(
            (st) => st.contains(WidgetState.focused) ? base : white,
          ),
          backgroundColor: WidgetStateProperty.resolveWith(
            (st) => st.contains(WidgetState.focused)
                ? white
                : Colors.white.withValues(alpha: function || small ? .08 : .04),
          ),
        ),
        child: FittedBox(
          fit: BoxFit.scaleDown,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 8 * scale,
            children: [
              if (function) WpGlyph(icon, size: 24 * scale),
              Text(
                label,
                style: TextStyle(
                  fontSize: (small || function ? 24 : 34) * scale,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Suggestion extends StatelessWidget {
  const _Suggestion(this.name, this.query, this.author, this.scale, this.press);
  final String name, query;
  final bool author;
  final double scale;
  final VoidCallback press;
  @override
  Widget build(BuildContext context) {
    final at = name.startsWith(query) ? 0 : name.indexOf(' $query') + 1;
    return Press(
      name,
      press,
      SizedBox(
        height: 54 * scale,
        child: Row(
          spacing: 14 * scale,
          children: [
            WpGlyph(
              author ? Icons.history_edu_outlined : Icons.search,
              size: 22 * scale,
              color: muted,
            ),
            Expanded(
              child: Text.rich(
                TextSpan(
                  style: type(24 * scale, color: muted),
                  children: [
                    TextSpan(text: name.substring(0, at)),
                    TextSpan(text: query, style: type(24 * scale, bold: true)),
                    TextSpan(text: name.substring(at + query.length)),
                  ],
                ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ],
        ),
      ),
      radius: 14,
    );
  }
}
