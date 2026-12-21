import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../books.dart';
import 'writing_session.dart';

class VoiceEditor extends StatefulWidget {
  const VoiceEditor(this.data, this.chat, this.link, {super.key});
  final Session data;
  final VoidCallback chat, link;
  @override
  State<VoiceEditor> createState() => _VoiceEditor();
}

class _VoiceEditor extends State<VoiceEditor> {
  final field = TextEditingController();
  WritingSession get session =>
      widget.data.journal.writer(widget.data.selected);
  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  void send(String input) {
    if (input.trim().isEmpty) return;
    setState(() {
      session.propose(input, widget.data.notes);
      field.clear();
    });
  }

  @override
  Widget build(BuildContext context) {
    final s = session;
    final waiting = s.pending.isNotEmpty;
    final sample = s.active && !s.muted;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (s.active) ...[
          Row(
            children: [
              Expanded(
                child: text(
                  s.muted
                      ? 'Paused'
                      : s.dictate
                      ? 'Dictation'
                      : 'Review together',
                  16,
                ),
              ),
              circle(
                s.muted ? 'Resume' : 'Mute',
                s.muted ? Icons.mic_off : Icons.mic,
                () => setState(() => s.muted = !s.muted),
                size: 40,
              ),
              gap(7),
              circle(
                'End voice preview',
                Icons.stop_circle_outlined,
                () => setState(s.stop),
                primary: true,
                size: 40,
              ),
            ],
          ),
          if (sample) const _Wave(),
        ] else ...[
          text('Let’s work on this page', 20, book: true),
          gap(10),
          action(
            'Start voice editor',
            Icons.mic,
            () => setState(s.start),
            primary: true,
          ),
          action(
            'Dictate',
            Icons.graphic_eq,
            () => setState(() => s.start(dictating: true)),
            flat: true,
          ),
        ],
        text('Preview · Microphone off', 13, color: muted),
        gap(12),
        text('Working on', 14, color: gold),
        text(s.subject.isEmpty ? s.page.name : s.subject, 16, lines: 3),
        gap(12),
        if (waiting) ...[
          text('“${s.turns.last}”', 16, color: muted),
          gap(8),
          for (final item in s.pending)
            Press(
              'Include ${item.preview}',
              () => setState(() => item.keep = !item.keep),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 11),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    WpGlyph(
                      item.keep
                          ? Icons.check_circle_outline
                          : Icons.circle_outlined,
                      color: item.keep ? gold : muted,
                      size: 21,
                    ),
                    gap(10),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(
                            switch (item.action) {
                              Instruction.heading => 'Insert heading above',
                              Instruction.question => 'Add a question',
                              Instruction.link => 'Link to note',
                              Instruction.move => 'Move',
                              Instruction.dictate => 'New paragraph',
                            },
                            14,
                            color: gold,
                          ),
                          text(item.preview, 16),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          Wrap(
            spacing: 6,
            children: [
              if (s.pending.any((e) => e.keep))
                action(
                  'Apply selected',
                  Icons.check,
                  () => setState(s.apply),
                  primary: true,
                ),
              action(
                'Discard',
                Icons.close,
                () => setState(s.interrupt),
                flat: true,
              ),
            ],
          ),
          if (s.active)
            action(
              'Interrupt',
              Icons.graphic_eq,
              () => setState(s.interrupt),
              flat: true,
            ),
        ],
        if (s.warning != null) text(s.warning!, 15, color: gold),
        if (s.reversible)
          action(
            'Undo last edit',
            Icons.undo,
            () => setState(s.undo),
            flat: true,
          ),
        TextField(
          controller: field,
          textInputAction: TextInputAction.send,
          onSubmitted: send,
          decoration: InputDecoration(
            prefixIcon: const WpGlyph(Icons.edit_outlined, size: 18),
            suffixIcon: IconButton(
              tooltip: 'Send instruction',
              icon: const WpGlyph(Icons.arrow_upward),
              onPressed: () => send(field.text),
            ),
            hintText: s.dictate ? 'Dictate a paragraph' : 'Ask for an edit',
            border: OutlineInputBorder(
              borderRadius: BorderRadius.circular(24),
              borderSide: BorderSide.none,
            ),
            filled: true,
          ),
        ),
        if (!waiting && !s.dictate) ...[
          action(
            'Make a section',
            Icons.add,
            () =>
                send('Make a section and add a question: The price of waiting'),
            flat: true,
          ),
          action(
            'Add a question',
            Icons.add,
            () => send('Add a question'),
            flat: true,
          ),
          action('Link a note', Icons.add, widget.link, flat: true),
          action(
            'Move down',
            Icons.arrow_downward,
            () => send('Move down'),
            flat: true,
          ),
          action(
            'Continue in Ask',
            Icons.forum_outlined,
            widget.chat,
            flat: true,
          ),
        ],
        if (s.turns.isNotEmpty) ...[
          action(
            'Conversation · ${s.turns.length}',
            Icons.history,
            () => setState(() => s.expanded = !s.expanded),
            flat: true,
          ),
          if (s.expanded)
            for (final turn in s.turns.reversed) ...[
              text(turn, 15, color: muted),
              gap(12),
            ],
        ],
      ],
    );
  }
}

class _Wave extends StatefulWidget {
  const _Wave();
  @override
  State<_Wave> createState() => _AnimatedWave();
}

class _AnimatedWave extends State<_Wave> with SingleTickerProviderStateMixin {
  late final AnimationController phase = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 3600),
  );
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      phase.stop();
    } else if (!phase.isAnimating) {
      phase.repeat();
    }
  }

  @override
  void dispose() {
    phase.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      size: const Size(double.infinity, 46),
      painter: _Lines(phase),
    ),
  );
}

class _Lines extends CustomPainter {
  _Lines(this.phase) : super(repaint: phase);
  final Animation<double> phase;
  @override
  void paint(Canvas canvas, Size size) {
    for (final (i, colour) in [gold, muted, const Color(0xff8db2de)].indexed) {
      final path = Path()..moveTo(0, 23);
      for (int x = 0; x <= size.width; x++) {
        final p = x / size.width;
        path.lineTo(
          x.toDouble(),
          23 +
              math.sin(math.pi * p) *
                  math.sin(phase.value * 2 * math.pi + p * 8 + i * .8) *
                  10,
        );
      }
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.4
          ..color = colour.withValues(alpha: .72),
      );
    }
  }

  @override
  bool shouldRepaint(_Lines old) => phase != old.phase;
}
