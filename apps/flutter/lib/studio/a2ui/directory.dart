import 'package:material_ui/material_ui.dart';

import '../../ui/cards/jacket.dart';
import '../../ui/cards/shell.dart';
import '../../ui/motion.dart';
import '../../ui/press.dart';
import '../../ui/typography.dart';
import 'books/books.dart';
import 'registry.dart';
import 'story_data.dart';
import 'studio_scene.dart';

class Directory extends StatefulWidget {
  const Directory(this.open, {super.key});
  final ValueChanged<String> open;
  static String book = Uri.base.queryParameters['book'] ?? 'dracula';
  @override
  State<Directory> createState() => _DirectoryState();
}

class _DirectoryState extends State<Directory> {
  late final shelf = ScrollController(
    initialScrollOffset:
        104.0 * bookPacks.indexWhere((b) => b.id == Directory.book).clamp(0, 9),
  );

  @override
  void dispose() {
    shelf.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final pack = bookPacks.where((b) => b.id == Directory.book).firstOrNull;
    final groups = pack == null
        ? sceneGroups
        : [SceneGroup('What suits this book', pack.scenes)];
    return ListView(
      padding: EdgeInsets.fromLTRB(20, safe.top + 26, 20, safe.bottom + 30),
      children: [
        text(
          'What a book can do',
          34,
          weight: FontWeight.w700,
          tracking: -1,
          height: 1.08,
        ),
        const SizedBox(height: 22),
        SizedBox(
          height: 170,
          child: ListView(
            controller: shelf,
            scrollDirection: Axis.horizontal,
            clipBehavior: Clip.none,
            children: [
              _pick('dracula', 'Dracula', draculaCover, pack == null),
              for (final b in bookPacks)
                _pick(b.id, b.title, b.cover, b == pack),
            ],
          ),
        ),
        for (final group in groups) ...[
          Padding(
            padding: const EdgeInsets.fromLTRB(2, 30, 0, 10),
            child: text(group.name, 21, weight: FontWeight.w700, tracking: -.4),
          ),
          DecoratedBox(
            decoration: BoxDecoration(
              color: const Color(0xff17161a),
              borderRadius: BorderRadius.circular(24),
            ),
            child: Column(
              children: [
                for (final (i, scene) in group.scenes.indexed) ...[
                  if (i > 0)
                    const Padding(
                      padding: EdgeInsets.only(left: 18),
                      child: Divider(height: 1, color: cardLine),
                    ),
                  Press(
                    scene.title,
                    () => widget.open(scene.id),
                    radius: 24,
                    Padding(
                      padding: const EdgeInsets.fromLTRB(18, 13, 14, 13),
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                text(
                                  scene.title,
                                  17,
                                  weight: FontWeight.w600,
                                  tracking: -.2,
                                ),
                                text(scene.about, 14, color: cardQuiet),
                              ],
                            ),
                          ),
                          const Icon(
                            Icons.chevron_right_rounded,
                            size: 22,
                            color: Color(0xff77737a),
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ],
      ],
    );
  }

  Widget _pick(String id, String title, String cover, bool on) => Padding(
    padding: const EdgeInsets.only(right: 16),
    child: Press(
      title,
      () => setState(() => Directory.book = id),
      radius: 12,
      AnimatedOpacity(
        opacity: on ? 1 : .5,
        duration: motion(context, 260),
        child: AnimatedScale(
          scale: on ? 1 : .9,
          duration: motion(context, 260),
          child: Jacket(cover, width: 104, radius: 9),
        ),
      ),
    ),
  );
}
