import '../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import '../kit.dart';
import '../approval/provider_mark.dart';
import 'session.dart';

class ReplyToggle extends StatelessWidget {
  const ReplyToggle(this.state, {this.compact = false, super.key});
  final VoiceSession state;
  final bool compact;
  @override
  Widget build(BuildContext context) {
    final hint = state.spoken
        ? 'After the save is verified'
        : 'Confirm on screen only';
    final title = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text('Spoken reply', 16, bold: true),
        if (!compact) text(hint, 14, color: muted),
      ],
    );
    return Semantics(
      toggled: state.spoken,
      label: compact ? 'Spoken reply' : 'Spoken reply, $hint',
      onTap: state.toggle,
      excludeSemantics: true,
      child: Material(
        color: Tones.of(context).surface(context),
        borderRadius: BorderRadius.circular(16),
        child: InkWell(
          borderRadius: BorderRadius.circular(16),
          onTap: state.toggle,
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: compact ? 8 : 14,
              vertical: compact ? 4 : 7,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (compact) title else Expanded(child: title),
                const SizedBox(width: 8),
                IgnorePointer(
                  child: Switch(
                    materialTapTargetSize: MaterialTapTargetSize.padded,
                    value: state.spoken,
                    onChanged: (_) => state.toggle(),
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

class VoiceActions extends StatelessWidget {
  const VoiceActions(this.v, this.exit, {super.key});
  final VoiceSession v;
  final VoidCallback exit;

  Widget action(
    String label,
    VoidCallback? tap, {
    bool primary = false,
    Widget? icon,
  }) {
    return FilledButton(
      key: ValueKey(label),
      onPressed: tap,
      style: FilledButton.styleFrom(
        backgroundColor: primary ? white : glass,
        foregroundColor: primary ? base : white,
        minimumSize: const Size(0, 48),
        visualDensity: VisualDensity.standard,
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      ),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: [
          ?icon,
          Flexible(child: Text(label, textAlign: TextAlign.center)),
        ],
      ),
    );
  }

  Widget pair(Widget first, Widget second, {bool start = false}) =>
      LayoutBuilder(
        builder: (_, box) => box.maxWidth >= 440
            ? Row(
                spacing: 12,
                children: [
                  Expanded(flex: start ? 13 : 10, child: first),
                  Expanded(flex: 10, child: second),
                ],
              )
            : Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: start ? 14 : 10,
                children: [first, second],
              ),
      );

  @override
  Widget build(BuildContext context) {
    if (v.idle && v.account == 'available') {
      return action(
        v.practice ? 'Start practice' : 'Sign in with ChatGPT',
        () => v.media.connect(),
        primary: true,
        icon: v.practice
            ? const WpGlyph(Icons.graphic_eq)
            : ProviderMark.openai.glyph(21),
      );
    }
    if (v.idle && v.account == 'connecting') {
      return action(
        'Cancel',
        () => v.media.close(),
        icon: const WpGlyph(Icons.close),
      );
    }
    if (v.idle && v.connected) {
      return pair(
        action(
          v.mode == 'mic' ? 'Start microphone' : 'Try sample',
          v.start,
          primary: true,
          icon: WpGlyph(
            v.mode == 'mic' ? Icons.mic : Icons.bookmark_add_outlined,
          ),
        ),
        action(v.practice ? 'End practice' : 'Sign out', () => v.media.close()),
        start: true,
      );
    }
    if (v.active) {
      return action(
        v.replying
            ? 'Stop reply'
            : v.practice
            ? 'Stop'
            : 'Stop and sign out',
        v.stop,
        icon: WpGlyph(v.replying ? Icons.pause : Icons.close),
      );
    }
    if (!v.settled) return const SizedBox.shrink();
    final home = action(
      'Back to Home',
      exit,
      primary: !(v.pending && v.canReview),
      icon: const WpGlyph(Icons.menu_book),
    );
    if (!v.canReview) return home;
    final expected = v.receipt;
    return pair(
      action(
        v.pending ? 'Check bookmark' : 'Undo bookmark',
        !v.reviewing && (v.pending || v.undoReady)
            ? () => v.review(expected)
            : null,
        primary: v.pending,
      ),
      home,
    );
  }
}
