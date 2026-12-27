import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';

typedef NewsShown = ({bool books, bool guides, bool replies, bool reminder});

class NewsPreview extends StatelessWidget {
  const NewsPreview(this.shown, {super.key});
  final NewsShown shown;

  static const _night = [
    Color(0xff16355f),
    Color(0xff3a6796),
    Color(0xffb98a5e),
  ];
  static const _day = [Color(0xff6fa9d6), Color(0xffa9cde4), Color(0xfff2d3a4)];

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final paper = Tones.of(context) == Tones.paper;
    final time = MaterialLocalizations.of(
      context,
    ).formatTimeOfDay(const TimeOfDay(hour: 20, minute: 0));
    return ExcludeSemantics(
      child: Container(
        margin: const EdgeInsets.only(bottom: 24),
        padding: const EdgeInsets.fromLTRB(20, 30, 20, 24),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(26),
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: paper ? _day : _night,
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 10,
          children: [
            Padding(
              padding: const EdgeInsets.only(bottom: 14),
              child: Text(
                time,
                textAlign: TextAlign.center,
                style: type(
                  56,
                  weight: FontWeight.w600,
                  tracking: -1.6,
                  height: 1.1,
                  color: Colors.white,
                ),
              ),
            ),
            _News(
              w.clientUpdateBooks,
              w.wideNewsBook,
              WpSymbol.library,
              const Color(0xffff8b12),
              on: shown.books,
            ),
            _News(
              w.clientUpdateXray,
              w.wideNewsGuide,
              WpSymbol.xray,
              const Color(0xff00a5b9),
              on: shown.guides,
            ),
            _News(
              w.clientAdminReplies,
              w.wideNewsReply,
              WpSymbol.mail,
              const Color(0xffef3261),
              on: shown.replies,
            ),
            _News(
              w.phoneReminder,
              w.wideNewsReminder,
              WpSymbol.clock,
              const Color(0xff5856d6),
              on: shown.reminder,
            ),
          ],
        ),
      ),
    );
  }
}

class _News extends StatelessWidget {
  const _News(
    this.title,
    this.words,
    this.symbol,
    this.color, {
    required this.on,
  });
  final String title, words;
  final WpSymbol symbol;
  final Color color;
  final bool on;

  @override
  Widget build(BuildContext context) {
    final paper = Tones.of(context) == Tones.paper;
    final ink = paper ? const Color(0xff1c1c1e) : Colors.white;
    return AnimatedOpacity(
      opacity: on ? 1 : .42,
      duration: motion(context, 260),
      child: AnimatedScale(
        scale: on ? 1 : .96,
        duration: motion(context, 260),
        curve: Curves.easeOutCubic,
        child: Container(
          padding: const EdgeInsets.fromLTRB(14, 12, 16, 12),
          decoration: BoxDecoration(
            color: paper ? const Color(0xe6ffffff) : const Color(0xb3242a36),
            borderRadius: BorderRadius.circular(20),
          ),
          child: Row(
            spacing: 12,
            children: [
              PlainTile(symbol, color, side: 34),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      title,
                      15,
                      weight: FontWeight.w600,
                      tracking: -.2,
                      color: ink,
                    ),
                    text(
                      words,
                      15,
                      tracking: -.2,
                      color: ink.withValues(alpha: .84),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
