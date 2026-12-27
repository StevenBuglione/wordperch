import 'package:material_ui/material_ui.dart';

import '../../domain/activity.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'activity_panel.dart';
import 'activity_review.dart';
import 'activity_words.dart';

class ActivityButton extends StatelessWidget {
  const ActivityButton(this.session, this.open, {super.key});
  final LibrarySession session;
  final Future<void> Function(String?) open;

  Future<void> show(BuildContext context) async {
    final feed = session.activity;
    if (feed == null) return;
    final target = await showActivity(context, feed);
    if (!context.mounted ||
        target == null ||
        ModalRoute.isCurrentOf(context) != true) {
      return;
    }
    final job = target.job;
    if (target.action == JobAction.open && job?.thread != null) {
      await open(job!.thread);
      return;
    }
    if (session.api.isDisplay || displayOf(context).couch) return;
    try {
      await reviewJob(context, session, job);
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final feed = session.activity;
    if (feed == null) return const SizedBox.shrink();
    final d = displayOf(context), tv = d.couch;
    final size = tv ? 26.0 : 16.0;
    final tones = Tones.of(context);
    return ListenableBuilder(
      listenable: feed,
      builder: (c, _) {
        final rows = feed.activity;
        if (!rows.visible) return const SizedBox.shrink();
        final live = rows.badge > 0;
        return Semantics(
          container: true,
          liveRegion: true,
          child: Press(
            rows.spoken(context.words),
            () => show(context),
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44),
              child: Center(
                child: Container(
                  padding: EdgeInsets.symmetric(
                    horizontal: tv ? 20 : 12,
                    vertical: tv ? 12 : 8,
                  ),
                  decoration: pane(fill: tones.raised),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: tv ? 10 : 6,
                    children: [
                      if (live)
                        SizedBox.square(
                          dimension: size,
                          child: CircularProgressIndicator(
                            strokeWidth: 2,
                            color: tones.ink,
                          ),
                        )
                      else
                        WpGlyph(Icons.check, size: size, color: tones.ink),
                      text(
                        live ? '${rows.badge}' : context.words.commonDone,
                        tv ? 24 : 14,
                        bold: true,
                        phone: PhoneText.second,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
