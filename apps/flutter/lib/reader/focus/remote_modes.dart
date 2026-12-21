import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'remote_key.dart';

class RemoteModes extends StatelessWidget {
  const RemoteModes(this.reader, this.nodes, {this.hide, super.key});
  final ReadingSession reader;
  final Map<PlayerTarget, FocusNode> nodes;
  final VoidCallback? hide;
  static const choices = [
    PlayerTarget.focus,
    PlayerTarget.listen,
    PlayerTarget.page,
  ];

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final active = reader.listening
        ? PlayerTarget.listen
        : reader.focus
        ? PlayerTarget.focus
        : PlayerTarget.page;
    final labels = {
      PlayerTarget.focus: w.settingsFocus,
      PlayerTarget.listen: w.settingsListen,
      PlayerTarget.page: w.settingsPage,
    };
    void choose(PlayerTarget target) {
      if (active == target) {
        if (hide != null) {
          hide!();
        } else {
          nodes[PlayerTarget.play]!.requestFocus();
        }
        return;
      }
      hide?.call();
      if (target == PlayerTarget.listen) {
        reader.listen();
      } else {
        reader.mode(target == PlayerTarget.focus);
      }
    }

    return ListenableBuilder(
      listenable: Listenable.merge([
        for (final choice in choices) nodes[choice],
      ]),
      builder: (context, _) {
        final open = choices.any((key) => nodes[key]!.hasPrimaryFocus);
        return AnimatedSize(
          duration: motion(context, 210),
          curve: Curves.easeOutCubic,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 8,
            children: [
              for (final target in choices)
                if (open || target == active)
                  RemoteKey(
                    target,
                    nodes[target]!,
                    labels[target]!,
                    open
                        ? () => choose(target)
                        : () => nodes[target]!.requestFocus(),
                    key: ValueKey(target),
                    selected: target == active,
                    collapsed: !open,
                  ),
            ],
          ),
        );
      },
    );
  }
}
