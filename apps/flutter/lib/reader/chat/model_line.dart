import 'package:material_ui/material_ui.dart';

import '../../domain/chat_models.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../panel_row.dart';
import 'chat_words.dart';

String tokens(int n) {
  if (n >= 1000000) {
    final tenths = (n + 50000) ~/ 100000;
    return tenths % 10 == 0
        ? '${tenths ~/ 10}M'
        : '${tenths ~/ 10}.${tenths % 10}M';
  }
  return n >= 1000 ? '${(n + 500) ~/ 1000}K' : '$n';
}

class AccountHeading extends StatelessWidget {
  const AccountHeading(this.account, {super.key});
  final ModelAccount account;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 18, 8, 5),
      child: Row(
        children: [
          if (account.monogram.isNotEmpty) ...[
            Container(
              alignment: Alignment.center,
              width: tv ? 48 : 32,
              height: tv ? 48 : 32,
              decoration: pane(radius: 12),
              child: ExcludeSemantics(
                child: text(
                  account.monogram.characters.take(2).toString().toUpperCase(),
                  tv ? 18 : 13,
                  bold: true,
                ),
              ),
            ),
            gap(12),
          ],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 3,
              children: [
                Semantics(
                  header: true,
                  child: text(
                    [account.label, ?account.account].join(' · '),
                    tv ? 26 : 16,
                    bold: true,
                    phone: PhoneText.body,
                  ),
                ),
                text(account.cost, tv ? 22 : 13, color: muted),
                text(
                  account.privacy,
                  tv ? 22 : 13,
                  color: account.free ? gold : muted,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class ModelRow extends StatelessWidget {
  const ModelRow(
    this.line, {
    required this.current,
    required this.starred,
    required this.pick,
    required this.toggle,
    this.first = false,
    super.key,
  });
  final PickLine line;
  final bool current, starred, first;
  final VoidCallback pick;
  final VoidCallback? toggle;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final m = line.model, w = context.words;
    final label = line.named ? '${m.owner.label} · ${m.label}' : m.label;
    final facts = [
      if (m.context != null) w.aiModelContext(w.figures(tokens(m.context!))),
      if (m.free) w.aiModelFree else if (m.price != null) priced(w, m.price!),
    ];
    final badges = [
      if (m.reasoning) w.aiModelReasoning,
      if (m.tools) w.aiModelTools,
      if (m.vision) w.aiModelVision,
    ];
    final small = tv ? 20.0 : 12.0;
    return PanelRow(
      ListTile(
        enabled: m.enabled || starred && !tv,
        selected: current,
        selectedColor: displayOf(context).mobile ? Tones.of(context).ink : null,
        autofocus: tv && first && m.enabled,
        contentPadding: EdgeInsets.symmetric(
          horizontal: tv ? 22 : 12,
          vertical: tv ? 8 : 4,
        ),
        title: Text(
          label,
          style: TextStyle(
            fontSize: tv ? 25 : onPhone(context, 17, 16),
            fontWeight: FontWeight.w600,
          ),
        ),
        subtitle: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 5,
          children: [
            if (m.description != null)
              text(m.description!, tv ? 21 : 13, color: muted, lines: 2),
            if (facts.isNotEmpty || badges.isNotEmpty)
              Wrap(
                spacing: 7,
                runSpacing: 4,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  if (facts.isNotEmpty)
                    text(facts.join(' · '), small, color: muted),
                  for (final b in badges)
                    Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 6,
                        vertical: 2,
                      ),
                      decoration: pane(radius: 7),
                      child: text(b, small, color: muted),
                    ),
                ],
              ),
            if (m.hint != null) text(m.hint!, tv ? 20 : 13, color: gold),
          ],
        ),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (!tv && (m.enabled || starred))
              IconButton(
                style: IconButton.styleFrom(
                  minimumSize: const Size.square(44),
                  visualDensity: VisualDensity.standard,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
                tooltip: starred
                    ? w.aiModelUnstar(label)
                    : w.aiModelStar(label),
                onPressed: toggle,
                icon: WpGlyph(
                  starred ? Icons.star_rounded : Icons.star_border_rounded,
                  color: starred ? gold : muted,
                ),
              )
            else if (tv && starred)
              const WpGlyph(Icons.star_rounded, color: gold),
            if (current)
              WpGlyph(
                Icons.check,
                color: displayOf(context).mobile
                    ? GlassSurface.selection(context)
                    : null,
                semanticLabel: context.words.studySelected,
              ),
          ],
        ),
        onTap: m.enabled ? pick : null,
      ),
    );
  }
}
