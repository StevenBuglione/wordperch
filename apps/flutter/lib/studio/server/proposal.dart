import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import 'facts.dart';
import 'home_page.dart';
import 'home_story.dart';
import 'visit.dart';

class ServerProposal extends StatelessWidget {
  const ServerProposal(
    this.take, {
    this.moment = 'day',
    this.paper = false,
    super.key,
  });
  final String take, moment;
  final bool paper;

  @override
  Widget build(BuildContext context) {
    final facts = HomeFacts.all[moment] ?? HomeFacts.day;
    return Directionality(
      textDirection: TextDirection.ltr,
      child: ToneScope(
        paper ? Tones.paper : Tones.phoneDark,
        child: Theme(
          data: ThemeData(
            brightness: paper ? Brightness.light : Brightness.dark,
            splashFactory: NoSplash.splashFactory,
          ),
          child: Material(
            type: MaterialType.transparency,
            child: Overlay.wrap(
              child: switch (take) {
                'b' => ServerHomeB(facts),
                'visit' => ServerVisit(facts),
                _ => ServerHomeA(facts),
              },
            ),
          ),
        ),
      ),
    );
  }
}
