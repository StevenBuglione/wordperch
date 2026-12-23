import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/ground.dart';
import '../../ui/paper_glow.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../library_session.dart';
import '../phone_chrome.dart';

class RoomLight extends StatelessWidget {
  const RoomLight(this.session, this.book, {this.reach = .5, super.key});
  final LibrarySession session;
  final String? book;
  final double reach;

  @override
  Widget build(BuildContext context) {
    final edge = PhoneChrome.backgroundOf(context);
    final tone = Tones.of(context);
    final canvas = tone.navigationCanvas;
    final id = book;
    return Positioned(
      top: -edge.top,
      bottom: -edge.bottom,
      left: 0,
      right: 0,
      child: IgnorePointer(
        child: ToneGround(
          canvas,
          child: id == null
              ? null
              : AnimatedSwitcher(
                  duration: motion(context, 620),
                  child: Stack(
                    key: ValueKey(id),
                    fit: StackFit.expand,
                    children: [
                      if (tone == Tones.paper)
                        BookTint(session, id, (_, colors) => PaperGlow(colors))
                      else
                        BookLight(
                          session,
                          CatalogBook.fromJson({
                            'id': id,
                            'title': '',
                            'library': '',
                          }),
                          const SizedBox.expand(),
                          navigation: true,
                          dim: .18,
                        ),
                      DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            stops: [0, reach * .45, reach],
                            colors: [
                              canvas.withValues(alpha: .18),
                              canvas.withValues(alpha: .5),
                              canvas,
                            ],
                          ),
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
