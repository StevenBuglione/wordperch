import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoActivityIndicator;
import 'package:material_ui/material_ui.dart';

import '../../data/task_feed.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'activity_words.dart';

class ActivityStanding extends StatelessWidget {
  const ActivityStanding(this.feed, {super.key});
  final TaskFeed feed;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: feed,
    builder: (context, _) {
      final now = feed.activity;
      if (now.attention > 0) {
        return MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.4,
          child: CountBadge(now.attention),
        );
      }
      if (now.badge == 0) return const SizedBox.shrink();
      return Semantics(
        label: now.spoken(context.words),
        child: const CupertinoActivityIndicator(),
      );
    },
  );
}
