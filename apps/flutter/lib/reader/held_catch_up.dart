import 'package:material_ui/material_ui.dart';

import '../domain/catch_up_words.dart';
import '../kit.dart';
import '../ui/menu_hold.dart';
import '../ui/menu_look.dart';
import '../ui/wp_glyph.dart';

class HeldCatchUp {
  const HeldCatchUp(this.about, this.open);
  final String about;
  final VoidCallback open;
}

class CatchUpChoice extends StatefulWidget {
  const CatchUpChoice(this.about, this.run, {super.key});
  final String about;
  final VoidCallback run;

  @override
  State<CatchUpChoice> createState() => _CatchUpChoiceState();
}

class _CatchUpChoiceState extends State<CatchUpChoice> {
  static const _size = 14.0, _line = 1.3;
  late final _opened = widget.about;

  @override
  Widget build(BuildContext context) {
    final large = MenuLook.of(context).large;
    final about = large ? _opened : widget.about;
    final name = const CatchUpWords().ask;
    return MenuChoice(
      '$name. $about',
      widget.run,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 9, 12, 9),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 14,
          children: [
            WpGlyph(
              Icons.history,
              size: MenuLook.mark * MenuLook.of(context).marks,
              color: Tones.of(context).ink,
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  text(name, MenuLook.words, tracking: -.25),
                  ConstrainedBox(
                    constraints: BoxConstraints(
                      minHeight:
                          MediaQuery.textScalerOf(context).scale(_size) *
                          _line *
                          2,
                    ),
                    child: AnimatedSwitcher(
                      duration: motion(context, 240),
                      layoutBuilder: (now, before) =>
                          Stack(children: [...before, ?now]),
                      child: KeyedSubtree(
                        key: ValueKey(about),
                        child: text(
                          about,
                          _size,
                          height: _line,
                          tracking: -.1,
                          lines: large ? null : 2,
                          color: GlassSurface.quiet(
                            context,
                            Tones.of(context).coverCaption,
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
