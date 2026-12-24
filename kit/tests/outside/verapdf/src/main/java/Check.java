import java.io.FileInputStream;
import java.util.Map;
import java.util.TreeMap;
import org.verapdf.gf.foundry.VeraGreenfieldFoundryProvider;
import org.verapdf.pdfa.Foundries;
import org.verapdf.pdfa.PDFAParser;
import org.verapdf.pdfa.PDFAValidator;
import org.verapdf.pdfa.flavours.PDFAFlavour;
import org.verapdf.pdfa.results.TestAssertion;
import org.verapdf.pdfa.results.ValidationResult;

/** Checks each PDF against the standard it says it meets: {@code 2b=paper.pdf ua1=talk.pdf}. */
public class Check {
    /** Says what each file breaks, a rule a line with how many times; ends with 1 when one breaks any. */
    public static void main(String[] arguments) {
        VeraGreenfieldFoundryProvider.initialise();
        boolean refused = false;
        for (String argument : arguments) {
            String[] parts = argument.split("=", 2);
            PDFAFlavour standard = PDFAFlavour.byFlavourId(parts[0]);
            // A name it does not know would be checked against nothing.
            if (standard == PDFAFlavour.NO_FLAVOUR) {
                System.out.println("no standard named " + parts[0]);
                refused = true;
                continue;
            }
            refused |= !meets(standard, parts[1]);
        }
        System.exit(refused ? 1 : 0);
    }

    /** Whether a file meets a standard. */
    private static boolean meets(PDFAFlavour standard, String file) {
        try (PDFAParser parser = Foundries.defaultInstance().createParser(new FileInputStream(file), standard);
                PDFAValidator validator =
                        Foundries.defaultInstance().createValidator(standard, 100_000, false, false, false)) {
            ValidationResult result = validator.validate(parser);
            System.out.println((result.isCompliant() ? "meets " : "BREAKS ") + standard + ": " + file);
            Map<String, Integer> broken = new TreeMap<>();
            for (TestAssertion one : result.getTestAssertions()) {
                if (one.getStatus() == TestAssertion.Status.FAILED) {
                    broken.merge(one.getRuleId().getClause() + ": " + one.getMessage(), 1, Integer::sum);
                }
            }
            broken.forEach((rule, times) -> System.out.println("  " + times + " times " + rule));
            return result.isCompliant();
        } catch (Exception problem) {
            System.out.println("cannot read " + file + ": " + problem);
            return false;
        }
    }
}
