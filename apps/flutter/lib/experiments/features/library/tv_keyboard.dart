import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import 'search_model.dart';

class TvKeyboard extends StatefulWidget {
  const TvKeyboard(this.type, {super.key});
  final ValueChanged<String> type;
  @override
  State<TvKeyboard> createState() => _TvKeyboardState();
}

class _TvKeyboardState extends State<TvKeyboard> {
  bool digits = false;
  @override
  Widget build(BuildContext context) {
    final query = context.select<SearchModel, String>((m) => m.query);
    final keys = digits ? '1234567890' : 'abcdefghijklmnopqrstuvwxyz';
    final ink = Tones.of(context).ink;
    return Align(
      alignment: Alignment.topLeft,
      child: FittedBox(
        fit: BoxFit.scaleDown,
        alignment: Alignment.topLeft,
        child: Padding(
          padding: const EdgeInsets.only(top: 22),
          child: Column(
            spacing: 12,
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 408,
                padding: const EdgeInsets.all(4),
                decoration: pane(fill: ink.withValues(alpha: .065)),
                child: Row(
                  children: [
                    for (final numberMode in [false, true])
                      Expanded(
                        child: _Mode(
                          numberMode ? '123' : 'ABC',
                          digits == numberMode,
                          () => setState(() => digits = numberMode),
                        ),
                      ),
                  ],
                ),
              ),
              for (var row = 0; row < keys.length; row += 6)
                Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 8,
                  children: [
                    for (var i = row; i < row + 6 && i < keys.length; i++)
                      _Key(
                        keys[i],
                        61,
                        () => widget.type(query + keys[i]),
                        first: i == 0,
                      ),
                  ],
                ),
              Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 8,
                children: [
                  _Key('Space', 140, () {
                    if (query.isNotEmpty && !query.endsWith(' ')) {
                      widget.type('$query ');
                    }
                  }),
                  _Key('Delete', 130, () {
                    if (query.isNotEmpty) {
                      widget.type(query.characters.skipLast(1).toString());
                    }
                  }),
                  _Key('Clear all', 116, () => widget.type('')),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Mode extends StatelessWidget {
  const _Mode(this.label, this.selected, this.choose);
  final String label;
  final bool selected;
  final VoidCallback choose;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: selected,
    child: Press(
      label,
      choose,
      Container(
        alignment: Alignment.center,
        height: 54,
        decoration: pane(
          fill: Tones.of(context).ink.withValues(alpha: selected ? .13 : 0),
        ),
        child: text(label, 25, color: selected ? white : muted),
      ),
      grow: false,
    ),
  );
}

class _Key extends StatelessWidget {
  const _Key(this.label, this.width, this.press, {this.first = false});
  final String label;
  final double width;
  final VoidCallback press;
  final bool first;

  @override
  Widget build(BuildContext context) => Press(
    label,
    press,
    Builder(
      builder: (c) {
        final active = Focus.of(c).hasPrimaryFocus;
        return Container(
          alignment: Alignment.center,
          width: width,
          height: 62,
          decoration: pane(
            radius: 17,
            fill: active ? Tones.of(c).ink : Colors.transparent,
          ),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: text(
              label,
              width < 80 ? 35 : 26,
              color: active ? base : white,
              bold: active,
            ),
          ),
        );
      },
    ),
    first: first,
    grow: false,
    solidFocus: true,
    radius: 17,
  );
}
