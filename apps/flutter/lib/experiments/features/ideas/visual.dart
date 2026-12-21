import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import 'discovery.dart';
import 'evidence.dart';
import 'workshop.dart';

class IdeaVisual extends StatefulWidget {
  const IdeaVisual(
    this.d,
    this.f,
    this.visit,
    this.save,
    this.redraw, {
    super.key,
  });
  final Display d;
  final Discovery f;
  final ValueChanged<Discovery> visit;
  final VoidCallback save, redraw;
  @override
  State<IdeaVisual> createState() => _IdeaVisualState();
}

class _IdeaVisualState extends State<IdeaVisual> {
  @override
  Widget build(BuildContext context) {
    final f = widget.f;
    final d = widget.d;
    final c = Controls(context, d);
    final s = c.nav.data;
    final options = f.model
        ? ['80 members', '81 members', '90 members']
        : ['The watch bells', 'The tide lines', 'The ferry lights'];
    return switch (f.page) {
      Destination.simulate ||
      Destination.critique => Membership(d, f, widget.redraw),
      Destination.manuscript => Proposal(d, f, widget.save),
      Destination.slides => Slides(d, f, widget.redraw),
      Destination.lesson => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (i, label) in options.indexed) ...[
            ToolRow(d, label, () {
              f.choice = i;
              widget.redraw();
            }, checked: f.choice == i),
            gap(9),
          ],
          if (f.choice >= 0)
            c.note(
              f.choice != 1
                  ? f.model
                        ? 'Try again. The second month starts with 90 members.'
                        : 'Try again. Think of the lines on the map.'
                  : f.model
                  ? 'Exactly. Ten percent of 90 is nine. The club keeps 81 members.'
                  : 'Exactly. Each line on the map stands for one hour.',
            ),
        ],
      ),
      Destination.discoveries => Column(
        children: [
          if (s.discoveries.isEmpty)
            c.button(
              'Explore a story',
              () => widget.visit(f.child(Destination.ideas)),
            ),
          for (final item in s.discoveries) ...[
            Row(
              children: [
                Expanded(
                  child: ToolRow(
                    d,
                    item.title,
                    () => c.nav.restoreDiscovery(item.state),
                    subtitle:
                        '${item.state.trail.length} steps   ·   ${item.state.model ? "The Reader’s Club" : item.state.origin.title}',
                    icon: Icons.bookmark_outline,
                  ),
                ),
                circle(
                  'Remove ${item.title}',
                  Icons.delete_outline,
                  () => sheet(
                    context,
                    'Remove ${item.title}?',
                    Column(
                      children: [
                        option(
                          context,
                          'Remove',
                          Icons.delete,
                          () => setState(() => s.discoveries.remove(item)),
                        ),
                        option(context, 'Cancel', Icons.close, () {}),
                      ],
                    ),
                  ),
                  flat: true,
                ),
              ],
            ),
            gap(10),
          ],
        ],
      ),
      Destination.nudge => Column(
        children: [
          for (final (i, label) in [
            'Off',
            'Only when I ask',
            'When I pause',
          ].indexed) ...[
            ToolRow(
              d,
              label,
              () => c.profile.choose('suggestionMode', i),
              checked: c.profile.pick('suggestionMode') == i,
            ),
            gap(8),
          ],
        ],
      ),
      _ => Evidence(d, f, widget.visit, widget.redraw),
    };
  }
}
