import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'shell.dart';

class AskBar extends StatefulWidget {
  const AskBar({
    required this.items,
    required this.ask,
    this.hint = 'Change it, or ask why',
    super.key,
  });
  final List<String> items;
  final ValueChanged<String> ask;
  final String hint;
  @override
  State<AskBar> createState() => _AskBarState();
}

class _AskBarState extends State<AskBar> {
  final words = TextEditingController();

  @override
  void dispose() {
    words.dispose();
    super.dispose();
  }

  void say(String text) {
    if (text.trim().isEmpty) return;
    Haptics.press();
    words.clear();
    FocusScope.of(context).unfocus();
    widget.ask(text.trim());
    setState(() {});
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (widget.items.isNotEmpty)
        SizedBox(
          height: 44,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            clipBehavior: Clip.none,
            itemCount: widget.items.length,
            separatorBuilder: (_, _) => const SizedBox(width: 8),
            itemBuilder: (context, i) => Entrance(
              key: ValueKey(widget.items[i]),
              delay: i * 70,
              child: GestureDetector(
                onTap: () => say(widget.items[i]),
                child: Container(
                  alignment: Alignment.center,
                  padding: const EdgeInsets.symmetric(horizontal: 15),
                  decoration: BoxDecoration(
                    color: const Color(0xf02b292e),
                    borderRadius: BorderRadius.circular(24),
                    border: Border.all(color: const Color(0x1fffffff)),
                  ),
                  child: Text(
                    widget.items[i],
                    style: type(15, weight: FontWeight.w500, height: 1.2),
                  ),
                ),
              ),
            ),
          ),
        ),
      const SizedBox(height: 10),
      GlassSurface(
        radius: 27,
        overArtwork: true,
        child: SizedBox(
          height: 54,
          child: Row(
            children: [
              const SizedBox(width: 19),
              Expanded(
                child: TextField(
                  controller: words,
                  onChanged: (_) => setState(() {}),
                  onSubmitted: say,
                  cursorColor: Colors.white,
                  style: type(17, height: 1.25),
                  decoration: InputDecoration.collapsed(
                    hintText: widget.hint,
                    hintStyle: type(17, color: cardQuiet, height: 1.25),
                  ),
                ),
              ),
              Semantics(
                button: true,
                label: 'Send',
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () => say(words.text),
                  child: Padding(
                    padding: const EdgeInsets.all(6),
                    child: AnimatedContainer(
                      duration: motion(context, 180),
                      width: 42,
                      height: 42,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: words.text.trim().isEmpty
                            ? const Color(0x26ffffff)
                            : Colors.white,
                      ),
                      child: WpGlyph(
                        Icons.arrow_upward_rounded,
                        size: 21,
                        color: words.text.trim().isEmpty
                            ? cardQuiet
                            : Colors.black,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    ],
  );
}
