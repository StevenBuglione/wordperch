import '../../domain/reading_models.dart';
import '../i18n/language.dart';

String taskName(ReaderStrings w, String task) => switch (task) {
  'explain' => w.optionsTaskExplain,
  'ask' => w.optionsTaskAsk,
  'recap' => w.optionsTaskRecap,
  'quiz' => w.optionsTaskQuiz,
  'xray' => w.optionsTaskXray,
  'word' => w.optionsTaskWord,
  'study_prompt' => w.optionsTaskStudyPrompt,
  'chapter_summary' => w.optionsTaskChapterSummary,
  'conversation' => w.optionsTaskConversation,
  'read_aloud' => w.optionsTaskReadAloud,
  _ => w.optionsTaskReading,
};

String modelName(ReaderStrings w, ModelSettings state, String id) =>
    switch (id) {
      'auto' => w.optionsAutomatic,
      'source' => w.optionsSourcesOnly,
      'inherit' => w.optionsUseDefault,
      _ => state.find(id)?.label ?? w.optionsUnavailable,
    };
