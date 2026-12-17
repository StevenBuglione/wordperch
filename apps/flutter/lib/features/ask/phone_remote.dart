import 'turn_widgets.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/wp_glyph.dart';
import 'citation.dart';
import 'remote_session.dart';
import 'source_picker.dart';

/// Only mounted on the private display. A text edit invalidates the previous
/// preview. The simulated TV receives only the single reviewed question.
class PhoneRemote extends StatelessWidget {
  const PhoneRemote(
    this.d,
    this.view,
    this.remote,
    this.draft, {
    required this.show,
    required this.disconnect,
    required this.submit,
    required this.talk,
    super.key,
  });
  final Display d;
  final RemoteView view;
  final RemoteSession remote;
  final TextEditingController draft;
  final ValueChanged<RemoteView> show;
  final ValueChanged<String> submit;
  final VoidCallback disconnect, talk;

  @override
  Widget build(BuildContext context) {
    final data = context.read<AppNavigation>().data;
    final scope = data.scope;
    final ids = scope.matches.take(3).toList();
    final ready = remote.preview;
    return ColoredBox(
      color: base,
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          d.side + 20,
          d.top,
          d.side + 20,
          d.bottom + 8,
        ),
        child: Column(
          children: [
            Row(
              children: [
                const WpGlyph(Icons.tv, color: gold, size: 24),
                gap(12),
                Expanded(child: text('Living Room TV', 19)),
                circle('Disconnect', Icons.close, disconnect),
              ],
            ),
            gap(42),
            if (view == RemoteView.passage) ...[
              Padding(
                padding: const EdgeInsets.all(16),
                child: CitationText(d, Citation.forTurn(null, scope)),
              ),
              TurnLink(
                'Return to remote',
                Icons.chevron_left,
                () => show(RemoteView.compose),
              ),
            ] else ...[
              if (ids.isNotEmpty)
                Stack(
                  alignment: Alignment.center,
                  children: [
                    for (final (i, id) in ids.indexed.toList().reversed)
                      Transform.translate(
                        offset: Offset((i - (ids.length - 1) / 2) * 72, 0),
                        child: Jacket(id, 114),
                      ),
                  ],
                ),
              gap(20),
              text(scope.label, 34, book: true, align: TextAlign.center),
              if (ids.isNotEmpty)
                text(
                  ids.length == 1
                      ? limitOf(data, ids.first)
                      : 'Up to your place in each book',
                  16,
                  color: muted,
                ),
              gap(32),
              if (!remote.connected) ...[
                text(
                  'Only questions you send and their answers appear on TV. Your notes stay private.',
                  18,
                  color: muted,
                  height: 1.4,
                  align: TextAlign.center,
                ),
                gap(24),
                action('Connect to TV', Icons.tv, () {
                  remote.connected = true;
                  show(RemoteView.compose);
                }, primary: true),
              ] else if (view == RemoteView.confirm && ready != null) ...[
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.only(left: 16),
                  margin: const EdgeInsets.symmetric(vertical: 10),
                  decoration: const BoxDecoration(
                    border: Border(left: BorderSide(width: 3, color: gold)),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        'Ready to show on TV',
                        15,
                        weight: FontWeight.w500,
                        color: gold,
                      ),
                      gap(4),
                      text(ready, 20, book: true, height: 1.4),
                    ],
                  ),
                ),
                gap(18),
                action('Send to TV', Icons.send, () {
                  final message = remote.consume();
                  if (message != null) {
                    draft.clear();
                    show(RemoteView.compose);
                    submit(message);
                  }
                }, primary: true),
                TurnLink(
                  'Edit question',
                  Icons.edit_outlined,
                  () => show(RemoteView.compose),
                ),
                TurnLink('Talk instead', Icons.graphic_eq, talk),
              ] else ...[
                action('Talk', Icons.graphic_eq, talk, primary: true),
                gap(24),
                TextField(
                  controller: draft,
                  maxLines: 2,
                  minLines: 1,
                  style: type(17),
                  decoration: const InputDecoration(
                    filled: true,
                    hintText: 'Ask on TV',
                    prefixIcon: WpGlyph(Icons.chat_bubble_outline),
                  ),
                  onChanged: (value) => remote.draft = value,
                ),
                ValueListenableBuilder(
                  valueListenable: draft,
                  builder: (_, value, _) => value.text.trim().isEmpty
                      ? const SizedBox.shrink()
                      : TurnLink('Preview on phone', Icons.send, () {
                          remote.review();
                          if (remote.preview != null) {
                            show(RemoteView.confirm);
                          }
                        }),
                ),
                if (scope.book == 0)
                  TurnLink(
                    'Check passage privately',
                    Icons.menu_book,
                    () => show(RemoteView.passage),
                  ),
              ],
            ],
          ],
        ),
      ),
    );
  }
}
