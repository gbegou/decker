// Checks Word and PowerPoint files against the schemas of Office: dotnet run -- file.docx file.pptx
// Prints each fault with its place, and ends with 1 when there is one.
using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;

var faults = 0;
foreach (var version in new[] { FileFormatVersions.Office2016, FileFormatVersions.Microsoft365 })
{
    foreach (var name in args)
    {
        using OpenXmlPackage file = name.EndsWith(".pptx")
            ? PresentationDocument.Open(name, false)
            : WordprocessingDocument.Open(name, false);
        var found = new OpenXmlValidator(version).Validate(file).ToList();
        Console.WriteLine($"{version} {Path.GetFileName(name)}: {found.Count} faults");
        foreach (var fault in found)
        {
            Console.WriteLine($"  {fault.Part?.Uri} {fault.Path?.XPath}\n    {fault.Description}");
        }
        faults += found.Count;
    }
}
return faults > 0 ? 1 : 0;
