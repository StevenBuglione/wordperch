import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../catalog/samples.dart';
import '../library/covers.dart';
import 'discovery.dart';

class Membership extends StatelessWidget {
  const Membership(this.d, this.f, this.change, {super.key});
  final Display d;
  final Discovery f;
  final VoidCallback change;
  @override
  Widget build(BuildContext context) => Container(
    padding: EdgeInsets.all(d.meta),
    decoration: pane(radius: 22),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text('Monthly revenue   ·   Month ${f.month}', d.meta, color: muted),
        Wrap(
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 10,
          children: [
            text('\$${f.revenue}', d.meta * 2.6, book: true),
            text('${f.members(f.month)} members', d.meta, color: gold),
          ],
        ),
        gap(10),
        Semantics(
          label: 'Member count by month',
          value: List.generate(7, f.members).join(', '),
          child: SizedBox(
            width: double.infinity,
            height: d.couch
                ? 155
                : d.short
                ? 65
                : 110,
            child: CustomPaint(painter: _Trend(f.loss, f.month)),
          ),
        ),
        gap(6),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            text('Today', d.meta * .9, color: muted),
            text('6 months', d.meta * .9, color: muted),
          ],
        ),
        for (final (label, value, current, max, set)
            in <(String, String, int, int, ValueChanged<int>)>[
              ('Month', '${f.month}', f.month, 6, (v) => f.month = v),
              ('Monthly loss', '${f.loss}%', f.loss, 30, (v) => f.loss = v),
              ('Price', '\$${f.price}', f.price, 40, (v) => f.price = v),
            ])
          Row(
            children: [
              Expanded(child: text(label, d.meta)),
              circle('Decrease $label', Icons.remove, () {
                set((current - 1).clamp(label == 'Monthly loss' ? 0 : 1, max));
                change();
              }, size: d.couch ? 68 : 44),
              SizedBox(
                width: d.couch ? 94 : 58,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: text(
                    value,
                    d.meta * 1.09,
                    bold: true,
                    align: TextAlign.center,
                  ),
                ),
              ),
              circle('Increase $label', Icons.add, () {
                set((current + 1).clamp(0, max));
                change();
              }, size: d.couch ? 68 : 44),
            ],
          ),
      ],
    ),
  );
}

class _Trend extends CustomPainter {
  const _Trend(this.loss, this.month);
  final int loss, month;
  @override
  void paint(Canvas canvas, Size size) {
    final path = Path();
    Offset cursor = Offset.zero;
    double count = 100;
    final stroke = Paint()
      ..color = gold
      ..strokeWidth = 2
      ..style = PaintingStyle.stroke;
    for (int i = 0; i <= 6; i++) {
      final x = size.width * i / 6, y = size.height * (1 - count / 100);
      if (i == 0) {
        path.moveTo(x, y);
      } else {
        path.lineTo(x, y);
      }
      count *= 1 - loss / 100;
      if (i == month) cursor = Offset(x, y);
      canvas.drawLine(
        Offset(x, 0),
        Offset(x, size.height),
        Paint()..color = Colors.white10,
      );
    }
    canvas.drawPath(path, stroke);
    path
      ..lineTo(size.width, size.height)
      ..lineTo(0, size.height)
      ..close();
    canvas.drawPath(
      path,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0x7affc35c), Color(0x00ffc35c)],
        ).createShader(Offset.zero & size),
    );
    canvas.drawLine(cursor, Offset(cursor.dx, size.height), stroke);
    canvas.drawCircle(cursor, 4, Paint()..color = gold);
  }

  @override
  bool shouldRepaint(_Trend old) => old.loss != loss || old.month != month;
}

class Proposal extends StatefulWidget {
  const Proposal(this.d, this.f, this.save, {super.key});
  final Display d;
  final Discovery f;
  final VoidCallback save;
  @override
  State<Proposal> createState() => _Proposal();
}

class _Proposal extends State<Proposal> {
  late final draft = TextEditingController(text: widget.f.draft);
  String? previous;
  bool suggest = false;
  @override
  void dispose() {
    draft.dispose();
    super.dispose();
  }

  void replace(String next) {
    widget.f.draft = next;
    draft.value = TextEditingValue(
      text: next,
      selection: TextSelection.collapsed(offset: next.length),
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final sentence = widget.f.model
        ? 'Track how many founding members return after six months.'
        : 'If Jory had left, Mara might never have found someone to trust with the key.';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          widget.f.model ? 'Reading club pilot' : 'The meaning of the key',
          d.meta * 1.44,
          book: true,
        ),
        gap(10),
        TextField(
          controller: draft,
          onChanged: (s) => widget.f.draft = s,
          maxLines: d.short ? 3 : 7,
          style: type(d.meta * 1.1),
          decoration: const InputDecoration(
            filled: true,
            labelText: 'Your draft',
          ),
        ),
        gap(10),
        if (suggest) ...[
          text('Suggested addition', d.meta, color: gold),
          text(sentence, d.meta * 1.1, book: true),
          gap(8),
          Wrap(
            spacing: 10,
            children: [
              action(
                'Apply',
                null,
                () => setState(() {
                  previous = draft.text;
                  replace('$previous $sentence');
                  suggest = false;
                }),
                primary: true,
              ),
              action('Dismiss', null, () => setState(() => suggest = false)),
            ],
          ),
        ] else if (previous != null)
          action(
            'Undo edit',
            Icons.undo,
            () => setState(() {
              replace(previous!);
              previous = null;
            }),
          )
        else
          action(
            'Suggest an edit',
            Icons.auto_awesome_outlined,
            () => setState(() => suggest = true),
          ),
        gap(8),
        action('Save with sources', Icons.bookmark_outline, widget.save),
      ],
    );
  }
}

class Slides extends StatelessWidget {
  const Slides(this.d, this.f, this.change, {super.key});
  final Display d;
  final Discovery f;
  final VoidCallback change;
  @override
  Widget build(BuildContext context) {
    final i = f.slide;
    final title = (f.model
        ? ['The first 100', 'Month six', 'The next step']
        : ['The lesson', 'The watch', 'The decision'])[i];
    final body = f.model
        ? [
            '100 members at \$${f.price} each.',
            'At ${f.loss}% monthly loss, about ${f.members(6)} remain.',
            'Interview members before spending more.',
          ][i]
        : moments[i].detail;
    return Container(
      decoration: pane(radius: 24),
      padding: EdgeInsets.all(d.meta),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AnimatedSwitcher(
            duration: motion(context, 220),
            child: KeyedSubtree(
              key: ValueKey(i),
              child: text(title, d.meta * 1.61, book: true),
            ),
          ),
          gap(14),
          text(
            i == 2 && f.draft.isNotEmpty ? f.draft : body,
            d.meta * 1.28,
            height: 1.35,
            color: muted,
          ),
          gap(24),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              circle('Previous slide', Icons.chevron_left, () {
                f.slide = (i + 2) % 3;
                change();
              }),
              text('${i + 1} / 3', d.meta, color: gold),
              circle('Next slide', Icons.chevron_right, () {
                f.slide = (i + 1) % 3;
                change();
              }),
            ],
          ),
        ],
      ),
    );
  }
}
