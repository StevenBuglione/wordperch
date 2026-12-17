import '../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import '../approval/provider_mark.dart';
import '../kit.dart';
import '../reader/components.dart';
import '../reader/library_session.dart';
import 'actions.dart';
import 'bridge.dart';
import 'messages.dart';
import 'session.dart';
import 'vocabulary.dart';
import 'wave.dart';

class VoicePanel extends StatefulWidget {
  const VoicePanel(this.media, this.session, {super.key});
  final MediaBridge media;
  final LibrarySession session;
  @override
  State<VoicePanel> createState() => _VoicePanelState();
}

class _VoicePanelState extends State<VoicePanel> {
  late final v = VoiceSession(widget.media, widget.session);
  @override
  void initState() {
    super.initState();
    v.addListener(_refresh);
  }

  void _refresh() {
    if (mounted) setState(() {});
  }

  void _exit() {
    v.stop();
    Navigator.popUntil(context, (route) => route.isFirst);
  }

  @override
  void dispose() {
    v.removeListener(_refresh);
    v.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final compact = size.height < 520 && size.width >= 520;
    final colors = Tones.of(context);
    final quote = v.idle && v.connected;
    return Subpage(
      'Intelligence',
      SingleChildScrollView(
        padding: EdgeInsets.symmetric(
          horizontal: 18,
          vertical: compact ? 6 : 18,
        ),
        child: Align(
          alignment: Alignment.topCenter,
          child: AnimatedContainer(
            duration: motion(context, 240),
            constraints: const BoxConstraints(maxWidth: 660),
            padding: EdgeInsets.all(compact ? 12 : 18),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(22),
              gradient: LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [
                  colors.accent.withValues(alpha: v.active ? .20 : .09),
                  colors.control,
                ],
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: compact ? 8 : 14,
              children: [
                _Header(v, compact, _exit),
                if (!compact && !v.settled && v.account != 'ending' && !v.saved)
                  VoiceWave(v.active, colors.accent),
                Semantics(
                  liveRegion: true,
                  child: text(
                    v.headline,
                    quote ? 25 : 20,
                    bold: !quote,
                    book: quote,
                    height: 1.25,
                  ),
                ),
                text(v.detail, 14, height: 1.38, color: muted),
                if (v.settled && !v.practice) ...[
                  if (!v.media.stopped)
                    text(
                      'Voice stop unconfirmed. Check your Codex usage before starting again.',
                      15,
                      color: Colors.redAccent,
                    ),
                  if (!v.idle && v.account == 'unknown')
                    text(
                      'Sign-out unconfirmed. Check your active sessions in ChatGPT.',
                      15,
                      color: Colors.redAccent,
                    ),
                  if (v.media.estimate.isNotEmpty)
                    _Usage(creditEstimate(v.media.estimate)),
                ],
                if (!compact && quote) ReplyToggle(v),
                VoiceActions(v, _exit),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Header extends StatelessWidget {
  const _Header(this.v, this.compact, this.exit);
  final VoiceSession v;
  final bool compact;
  final VoidCallback exit;
  @override
  Widget build(BuildContext context) {
    final accent = Tones.of(context).accent;
    final icon = switch (v.phase) {
      Phase.speaking => Icons.volume_up_outlined,
      Phase.listening => Icons.graphic_eq,
      _ when v.saved => Icons.bookmark_outline,
      _ when v.practice => Icons.mic_none,
      _ => null,
    };
    return Row(
      spacing: 12,
      children: [
        CircleAvatar(
          radius: 22,
          backgroundColor: accent.withValues(alpha: .16),
          foregroundColor: accent,
          child: icon == null
              ? ProviderMark.openai.glyph(23)
              : WpGlyph(icon, size: 23),
        ),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(v.title, 19, bold: true),
              Semantics(
                liveRegion: true,
                child: text(v.status, 14, color: muted),
              ),
            ],
          ),
        ),
        if (compact && v.idle && v.connected) ReplyToggle(v, compact: true),
        IconButton(
          tooltip: 'Exit voice preview',
          onPressed: exit,
          icon: const WpGlyph(Icons.close),
        ),
      ],
    );
  }
}

class _Usage extends StatelessWidget {
  const _Usage(this.credits);
  final String? credits;
  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    container: true,
    child: Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: Tones.of(context).control,
        borderRadius: BorderRadius.circular(16),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 5,
        children: [
          text('This voice session', 14, color: muted),
          text(
            switch (credits) {
              null => 'Usage unconfirmed',
              '1' => 'Estimated 1 credit',
              _ => 'Estimated $credits credits',
            },
            18,
            bold: true,
          ),
          text(
            credits == null
                ? 'Your plan may have been charged. Check Codex usage before trying again.'
                : 'Codex provided this estimate. Your final usage may differ.',
            14,
            color: muted,
            height: 1.36,
          ),
        ],
      ),
    ),
  );
}
