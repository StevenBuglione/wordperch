import '../../app/destination.dart';

/// Local review copy. No tool invocation is authorized by an answer.
const ideas = <Destination, (String, String)>{
  Destination.ideas: (
    "Who does Mara trust?",
    "Mara trusts Elin’s reading of the river. She trusts Jory for a different reason. He kept watch long after he could have gone home.",
  ),
  Destination.handset: (
    "Who does Mara trust?",
    "Mara trusts Elin’s reading of the river. She trusts Jory for a different reason. He kept watch long after he could have gone home.",
  ),
  Destination.livevoice: (
    "Who does Mara trust?",
    "Mara trusts Elin’s reading of the river. She trusts Jory for a different reason. He kept watch long after he could have gone home.",
  ),
  Destination.kinship: (
    "Her mother’s lesson",
    "Her mother, Elin. A kitchen-table lesson in Chapter 2 becomes a way to get Jory through the gate in Chapter 7.",
  ),
  Destination.threadline: (
    "A promise kept",
    "The map tells Mara how much time she has. Jory’s decision to stay tells her who to trust with the key.",
  ),
  Destination.fork: (
    "What if Jory left?",
    "If Jory had gone home after his watch, Mara might have kept the key and missed the crossing. That possibility changes how we read his decision.",
  ),
  Destination.contrast: (
    "Two ways to tell time",
    "Elin teaches Mara to count the lines. Cal West explains why the water rises. Together, the two passages connect a family memory to a physical rhythm.",
  ),
  Destination.research: (
    "Look beyond the book?",
    "Preview one outside search for “how local tide tables work”. Only the query would leave the app. No book, notes or transcript. This demo uses a fictional result and costs nothing.",
  ),
  Destination.findings: (
    "The harbour has its own clock",
    "The imagined almanac adds a useful limit. Elin’s rule works for the harbour in the story. It’s no substitute for a local tide table.",
  ),
  Destination.simulate: ("Who stays?", ""),
  Destination.critique: (
    "What are we missing?",
    "The model treats every member alike. It ignores new readers, seasonal changes and the cost of keeping people. Test a lower loss rate before planning growth.",
  ),
  Destination.manuscript: (
    "Working draft",
    "Edit the idea in your own words. Review a suggested change before applying it.",
  ),
  Destination.slides: (
    "Present the idea",
    "A three-part presentation built from the current discussion. Step through it or return to the editable draft.",
  ),
  Destination.lesson: (
    "Teach it back",
    "A club starts with 100 members. Ten percent leave every month. How many remain after two months?",
  ),
  Destination.discoveries: (
    "Discoveries",
    "Reopen a saved idea with its sources, branches and edits. These samples last until you restart the example.",
  ),
  Destination.nudge: (
    "When to suggest ideas",
    "Choose how often connections appear. Suggestions never interrupt reading or playback. Background research stays off.",
  ),
  Destination.proof: (
    "Read the source",
    "Return to the same question when you’re done. Your reading position stays put.",
  ),
  Destination.unavailable: (
    "The lesson in the map",
    "The visual is unavailable. Elin taught Mara to read the map like a clock. Each line represents one hour.",
  ),
  Destination.anchorIdea: (
    "Start with this moment",
    "Mara reads the map like a clock. She counts the tide lines to see how long Jory has before the gate closes.",
  ),
};
const demoTurns = [
  (Destination.ideas, ""),
  (Destination.kinship, "Who was her mother?"),
  (Destination.threadline, "Show me how this unfolded."),
  (Destination.fork, "What if Jory had left?"),
  (Destination.contrast, "Where else have I read about tides?"),
  (Destination.research, "Can we look beyond the book?"),
  (Destination.findings, "Preview the fictional result."),
  (Destination.simulate, "Try a subscription model for my reading club."),
  (Destination.simulate, "What if only 5% leave every month?"),
  (Destination.critique, "What might I be missing?"),
  (Destination.manuscript, "Turn that into a plan."),
  (Destination.slides, "Show the plan as slides."),
  (Destination.lesson, "Test my understanding."),
];
Destination? destinationFor(String question) {
  final q = question.trim().toLowerCase();
  bool mentions(List<String> words) => words.any(q.contains);
  if (mentions(["what if", "instead", "alternate", "had left"]) &&
      !mentions(["%", "churn"])) {
    return Destination.fork;
  }
  if (mentions(["mother", "father", "family", "taught", "parents"]) ||
      RegExp(r'\belin\b').hasMatch(q)) {
    return Destination.kinship;
  }
  if (mentions(["timeline", "unfold", "when", "how did", "events"])) {
    return Destination.threadline;
  }
  if (mentions(["web", "outside", "research", "look up", "beyond the book"])) {
    return Destination.research;
  }
  if (mentions(["compare", "across", "other book", "where else"])) {
    return Destination.contrast;
  }
  if (mentions(["slide", "presentation"])) return Destination.slides;
  if (mentions(["draft", "plan", "document", "write"])) {
    return Destination.manuscript;
  }
  if (mentions(["quiz", "teach", "practice", "test my", "course"])) {
    return Destination.lesson;
  }
  if (mentions(["challenge", "missing", "overlook", "risk", "critique"])) {
    return Destination.critique;
  }
  if (mentions(["model", "business", "subscription", "churn", "%", "price"])) {
    return Destination.simulate;
  }
  if (mentions(["jory", "key"])) return Destination.kinship;
  if (mentions(["who", "relationship", "map"])) return Destination.ideas;
  if (mentions(["source", "passage", "citation"])) return Destination.proof;
  return null;
}
