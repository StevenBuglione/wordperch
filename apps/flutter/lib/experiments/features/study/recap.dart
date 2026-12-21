import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../catalog/samples.dart';
import '../library/covers.dart';
import 'practice.dart';
import 'quiz.dart' show Steps;

const recapRoutes = {
  Destination.sceneRecap,
  Destination.sceneMoments,
  Destination.sceneSummary,
  Destination.scope,
  Destination.sceneHandoff,
};

class Recap extends StatefulWidget {
  const Recap(this.d, this.visit, {super.key});
  final Display d;
  final Visit visit;
  @override
  State<Recap> createState() => _RecapState();
}

class _RecapState extends State<Recap> with WidgetsBindingObserver {
  late final nav = context.read<AppNavigation>();
  late int index = widget.visit.target == Destination.sceneMoments ? 1 : 0;
  late bool summary = widget.visit.target == Destination.sceneSummary;
  Timer? timer;
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    nav.addListener(leave);
  }

  void leave() {
    if (timer != null && nav.current != widget.visit) stop();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed && timer != null) stop();
  }

  void stop() {
    timer?.cancel();
    setState(() => timer = null);
  }

  void toggle() {
    if (timer != null) {
      stop();
      return;
    }
    setState(() {
      if (index == 2) index = 0;
      timer = Timer.periodic(const Duration(seconds: 5), (_) {
        if (index == 2) {
          stop();
        } else {
          setState(() => index++);
        }
      });
    });
  }

  void seek(int next) {
    timer?.cancel();
    setState(() {
      timer = null;
      index = next;
    });
  }

  @override
  void dispose() {
    nav.removeListener(leave);
    timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final c = Controls(context, d);
    final p = c.profile;
    if (widget.visit.target == Destination.scope) {
      return ToolPage(
        d,
        'Catch me up',
        'Where should we start?',
        'Only confirmed reading through Chapter 7. Unread sections stay hidden.',
        icon: Icons.history,
        controls: [
          c.cycle('scope', 'Include', [
            'Since last visit',
            'Through my place',
            'Chapter 7 only',
          ]),
          c.cycle('depth', 'Length', ['Story', 'Short', 'In detail']),
          c.cycle('angle', 'Perspective', ['Everyone', 'Mara', 'Jory']),
          c.toggle('Keep on Home', 'Reopen this version'),
          c.button(
            'Preview recap',
            () => nav.go(
              p.pick('depth') == 1
                  ? Destination.sceneSummary
                  : Destination.sceneRecap,
            ),
            Icons.history,
          ),
        ],
      );
    }
    final m = moments[summary ? 2 : index];
    final lead = summary ? 'The story so far' : m.title;
    final label = timer != null
        ? 'Pause'
        : index == 2
        ? 'Replay'
        : 'Play recap';
    final people = action(
      'Who’s who',
      Icons.people_outline,
      () => nav.go(Destination.scenePeople),
      flat: !d.couch,
      tv: d.couch,
    );
    final quiz = action(
      'Quiz me',
      Icons.lightbulb_outline,
      () => nav.go(Destination.sceneQuiz),
      tv: d.couch,
      primary: !summary,
    );
    return StudyStage(
      d,
      illustrated: !summary,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!summary)
            Steps(
              d,
              index,
              trailing: circle(
                label,
                timer == null ? Icons.play_arrow : Icons.pause,
                toggle,
                flat: true,
                size: d.couch ? 68 : 44,
              ),
            ),
          AnimatedSwitcher(
            duration: motion(context, 310),
            child: Column(
              key: ValueKey(lead),
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                text(
                  summary
                      ? 'Catch me up'
                      : 'Chapter ${m.chapter}   ·   ${index + 1} of 3',
                  d.meta,
                  color: gold,
                ),
                gap(12),
                text(lead, d.titleSize, book: true, height: 1.16),
                gap(14),
                text(
                  summary
                      ? 'Jory stayed at the river gate long after his watch ended. Mara trusted him with the key.\n\nNow the river is rising. The lines on her mother’s map tell Mara how much time they have left.'
                      : m.detail,
                  d.meta * 1.3,
                  height: 1.36,
                  color: muted,
                ),
              ],
            ),
          ),
          gap(14),
          Align(
            alignment: Alignment.centerLeft,
            child: action(
              'Read Chapter ${m.chapter} passage',
              Icons.menu_book,
              () => nav.go(Destination.scenePassage, id: summary ? 2 : index),
              flat: true,
              tint: gold,
              tv: d.couch,
            ),
          ),
          gap(22),
          Wrap(
            spacing: 14,
            runSpacing: 10,
            children: [
              if (summary) ...[
                action(
                  'Key moments',
                  Icons.history,
                  () => setState(() => summary = false),
                  primary: true,
                  tv: d.couch,
                  first: true,
                ),
                people,
                quiz,
              ] else ...[
                if (index > 0)
                  action(
                    'Previous',
                    Icons.chevron_left,
                    () => seek(index - 1),
                    tv: d.couch,
                  ),
                if (index < 2)
                  action(
                    'Next moment',
                    Icons.arrow_forward,
                    () => seek(index + 1),
                    primary: true,
                    tv: d.couch,
                    first: true,
                  )
                else
                  quiz,
              ],
            ],
          ),
          if (!summary) ...[
            gap(16),
            Wrap(
              spacing: 12,
              runSpacing: 8,
              children: [
                action(
                  'Short recap',
                  Icons.list,
                  () {
                    stop();
                    setState(() => summary = true);
                  },
                  flat: !d.couch,
                  tv: d.couch,
                ),
                people,
              ],
            ),
          ],
        ],
      ),
    );
  }
}
