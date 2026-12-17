import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/personal.dart';
import '../../kit.dart';

/// These are upper bounds for the connection. They never authorize a task.
class DeviceCapabilities extends StatefulWidget {
  const DeviceCapabilities(this.provider, {required this.passages, super.key});
  final PersonalProvider provider;
  final bool passages;

  @override
  State<DeviceCapabilities> createState() => _DeviceCapabilitiesState();
}

class _DeviceCapabilitiesState extends State<DeviceCapabilities> {
  bool expanded = false;
  @override
  Widget build(BuildContext context) {
    final chat = widget.provider == PersonalProvider.chatgpt;
    final highlight = chat && widget.passages;
    final rows = {
      'Text': highlight ? 'Explain highlights' : 'Input and output',
      'Images': highlight
          ? 'Unavailable'
          : chat
          ? 'Input only'
          : 'Input and output',
      'Voice': highlight
          ? 'Unavailable'
          : chat
          ? 'Unsupported'
          : 'Recorded audio',
    };
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(20),
          Row(
            children: [
              const WpGlyph(Icons.lock_outline, size: 18),
              gap(10),
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    context.words.optionsReadingAccess,
                    16,
                    bold: true,
                  ),
                ),
              ),
              Flexible(
                child: text(
                  highlight
                      ? context.words.optionsReadingAccessAsk
                      : context.words.commonOff,
                  15,
                  color: muted,
                ),
              ),
            ],
          ),
          gap(10),
          text(
            highlight
                ? context.words.optionsReadingAccessPassages
                : context.words.optionsReadingAccessLocal,
            14,
            color: muted,
            height: 1.4,
          ),
          Semantics(
            container: true,
            button: true,
            expanded: expanded,
            child: ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(context.words.optionsModelCapabilities),
              trailing: WpGlyph(
                expanded ? Icons.expand_less : Icons.expand_more,
              ),
              onTap: () => setState(() => expanded = !expanded),
            ),
          ),
          AnimatedSize(
            duration: motion(context, 180),
            curve: curve,
            alignment: Alignment.topCenter,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (expanded) ...[
                  for (final row in rows.entries)
                    Semantics(
                      container: true,
                      child: MergeSemantics(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 6),
                          child: Row(
                            children: [
                              Expanded(flex: 5, child: text(row.key, 15)),
                              Expanded(
                                flex: 7,
                                child: text(row.value, 14, color: muted),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  gap(10),
                  text(
                    highlight
                        ? context.words.optionsCapabilityRequirement
                        : chat
                        ? context
                              .words
                              .clientEligibleModelsCanReadImagesAndReply
                        : context
                              .words
                              .clientTextImagesAndRecordedAudioDependOn,
                    14,
                    color: muted,
                    height: 1.38,
                  ),
                  gap(12),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}
