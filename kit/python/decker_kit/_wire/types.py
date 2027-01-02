"""The messages of the wire as Python types. Generated; do not edit.

Written by ``python/tools/wire.py`` from ``schema.json``, which the Rust types of
``decker-host`` write. Every record is a ``TypedDict``; an enumeration whose variants
carry values is a ``Union`` of one ``TypedDict`` per variant (named ``Enum_Variant``),
each with a ``type`` field and, when it carries something, a ``value`` field.
"""

from __future__ import annotations

import typing as t

SCHEMA_FINGERPRINT = "875408247cc42952"
"""Fingerprint of ``schema.json``.

The program says its own in its answer to ``Hello``; if they differ, the package and the
program were not built from the same messages.
"""

class Access(t.TypedDict):
    name: str
    secret: str


class Acronym(t.TypedDict):
    form: "AcronymForm"
    key: str


AcronymForm = t.Literal["Auto", "Short", "Long", "Plural"]


Align = t.Literal["Left", "Center", "Right"]


Alignment = t.Literal["Left", "Center", "Right", "Top", "Middle", "Bottom"]


Amount = t.Union[float, str]


AnswerForm = t.Literal["Lines", "Blank", "Box", "Squares", "None"]


class _AnswerSpace_Optional(t.TypedDict, total=False):
    points: t.Optional[float]


class AnswerSpace(_AnswerSpace_Optional):
    form: "AnswerForm"
    size: float


Answers = t.Literal["space", "booklet", "none"]


Arrowheads = t.Literal["none", "end", "start", "both"]


class AssistantQuestion(t.TypedDict):
    number: int
    sentence: str


AssistantStanding = t.Literal["Idle", "Working", "Stopped", "Gone"]


class _AssistantState_Optional(t.TypedDict, total=False):
    question: t.Optional["AssistantQuestion"]


class AssistantState(_AssistantState_Optional):
    id: str
    last: str
    name: str
    standing: "AssistantStanding"


class AttachedFile(t.TypedDict):
    kind: str
    name: str
    path: str


class _Author_Optional(t.TypedDict, total=False):
    unread: t.Dict[str, str]


class Author(_Author_Optional):
    affiliations: t.List[int]
    corresponding: bool
    email: str
    name: str
    orcid: str


Axis = t.Literal["Horizontal", "Vertical"]


class Bank(t.TypedDict):
    beside: t.List[str]
    questions: t.List["Question"]
    title: str


class _BibChange_Put_Value_Optional(t.TypedDict, total=False):
    old: t.Optional[str]


class BibChange_Put_Value(_BibChange_Put_Value_Optional):
    entry: "BibEntryEdit"


class BibChange_Put(t.TypedDict):
    type: t.Literal["Put"]
    value: "BibChange_Put_Value"


class BibChange_Remove_Value(t.TypedDict):
    key: str


class BibChange_Remove(t.TypedDict):
    type: t.Literal["Remove"]
    value: "BibChange_Remove_Value"


class BibChange_RemoveMany_Value(t.TypedDict):
    keys: t.List[str]


class BibChange_RemoveMany(t.TypedDict):
    type: t.Literal["RemoveMany"]
    value: "BibChange_RemoveMany_Value"


class BibChange_AddKeyword_Value(t.TypedDict):
    keys: t.List[str]
    keyword: str


class BibChange_AddKeyword(t.TypedDict):
    type: t.Literal["AddKeyword"]
    value: "BibChange_AddKeyword_Value"


class BibChange_Duplicate_Value(t.TypedDict):
    key: str


class BibChange_Duplicate(t.TypedDict):
    type: t.Literal["Duplicate"]
    value: "BibChange_Duplicate_Value"


class BibChange_Rename_Value(t.TypedDict):
    key: str
    new_key: str


class BibChange_Rename(t.TypedDict):
    type: t.Literal["Rename"]
    value: "BibChange_Rename_Value"


class BibChange_Import_Value(t.TypedDict):
    text: str


class BibChange_Import(t.TypedDict):
    type: t.Literal["Import"]
    value: "BibChange_Import_Value"


BibChange_RenameKeyword_Value = t.TypedDict("BibChange_RenameKeyword_Value", {"from": str, "to": str})


class BibChange_RenameKeyword(t.TypedDict):
    type: t.Literal["RenameKeyword"]
    value: "BibChange_RenameKeyword_Value"


class BibChange_DeleteKeyword_Value(t.TypedDict):
    keyword: str


class BibChange_DeleteKeyword(t.TypedDict):
    type: t.Literal["DeleteKeyword"]
    value: "BibChange_DeleteKeyword_Value"


class BibChange_FromLibrary_Value(t.TypedDict):
    cite: bool
    clash: "OnClash"
    keys: t.List[str]


class BibChange_FromLibrary(t.TypedDict):
    type: t.Literal["FromLibrary"]
    value: "BibChange_FromLibrary_Value"


class BibChange_RemoveUncited(t.TypedDict):
    type: t.Literal["RemoveUncited"]


class BibChange_Take_Value(t.TypedDict):
    cite: bool
    clash: "OnClash"
    text: str


class BibChange_Take(t.TypedDict):
    type: t.Literal["Take"]
    value: "BibChange_Take_Value"


BibChange_Merge_Value = t.TypedDict("BibChange_Merge_Value", {"entry": "BibEntryEdit", "from": t.List[str], "into": str})


class BibChange_Merge(t.TypedDict):
    type: t.Literal["Merge"]
    value: "BibChange_Merge_Value"


class BibChange_MakeKeys_Value(t.TypedDict):
    keys: t.List[str]


class BibChange_MakeKeys(t.TypedDict):
    type: t.Literal["MakeKeys"]
    value: "BibChange_MakeKeys_Value"


class BibChange_TellApart_Value(t.TypedDict):
    keys: t.List[str]


class BibChange_TellApart(t.TypedDict):
    type: t.Literal["TellApart"]
    value: "BibChange_TellApart_Value"


class BibChange_RenameMany_Value(t.TypedDict):
    keys: t.List[t.Tuple[str, str]]


class BibChange_RenameMany(t.TypedDict):
    type: t.Literal["RenameMany"]
    value: "BibChange_RenameMany_Value"


class BibChange_SetSummary_Value(t.TypedDict):
    key: str
    text: str


class BibChange_SetSummary(t.TypedDict):
    type: t.Literal["SetSummary"]
    value: "BibChange_SetSummary_Value"


class BibChange_Attach_Value(t.TypedDict):
    file: "AttachedFile"
    key: str


class BibChange_Attach(t.TypedDict):
    type: t.Literal["Attach"]
    value: "BibChange_Attach_Value"


class BibChange_Detach_Value(t.TypedDict):
    key: str
    path: str


class BibChange_Detach(t.TypedDict):
    type: t.Literal["Detach"]
    value: "BibChange_Detach_Value"


class BibChange_ChangeFile_Value(t.TypedDict):
    file: "AttachedFile"
    key: str
    path: str


class BibChange_ChangeFile(t.TypedDict):
    type: t.Literal["ChangeFile"]
    value: "BibChange_ChangeFile_Value"


class BibChange_MoveFiles_Value(t.TypedDict):
    files: t.List[t.Tuple[str, str, str]]
    stored: bool


class BibChange_MoveFiles(t.TypedDict):
    type: t.Literal["MoveFiles"]
    value: "BibChange_MoveFiles_Value"


BibChange = t.Union["BibChange_Put", "BibChange_Remove", "BibChange_RemoveMany", "BibChange_AddKeyword", "BibChange_Duplicate", "BibChange_Rename", "BibChange_Import", "BibChange_RenameKeyword", "BibChange_DeleteKeyword", "BibChange_FromLibrary", "BibChange_RemoveUncited", "BibChange_Take", "BibChange_Merge", "BibChange_MakeKeys", "BibChange_TellApart", "BibChange_RenameMany", "BibChange_SetSummary", "BibChange_Attach", "BibChange_Detach", "BibChange_ChangeFile", "BibChange_MoveFiles"]


class BibEntries(t.TypedDict):
    duplicates: t.List[t.List[str]]
    entries: t.List["BibEntryRow"]
    files: t.List[str]
    keywords: t.List["KeywordCount"]
    separator: str
    similar: t.List[t.List[str]]
    uncited: t.List[str]
    unknown: t.List[str]
    unread: t.List[str]


_BibEntriesChanged_Optional = t.TypedDict("_BibEntriesChanged_Optional", {"import": t.Optional["ImportReport"], "key": t.Optional[str]}, total=False)


class BibEntriesChanged(_BibEntriesChanged_Optional):
    clashes: t.List[str]
    copied: t.List[str]
    count: int
    done: "Done"
    file: str
    renamed: t.List[t.Tuple[str, str]]
    told_apart: t.List[t.Tuple[str, str]]


class BibEntryEdit(t.TypedDict):
    fields: t.List["BibEntryField"]
    key: str
    kind: str


class BibEntryField(t.TypedDict):
    name: str
    raw: bool
    value: str


class _BibEntryRow_Optional(t.TypedDict, total=False):
    in_library: t.Optional[bool]


class BibEntryRow(_BibEntryRow_Optional):
    attached: t.List[str]
    authors: t.List[str]
    container: str
    differs: bool
    fields: t.List["BibEntryField"]
    file: str
    key: str
    keywords: t.List[str]
    kind: str
    missing: t.List[str]
    summary: str
    title: str
    uses: t.List["CitationUse"]
    year: str


class _BlankPage_Optional(t.TypedDict, total=False):
    label: t.Optional[str]


class BlankPage(_BlankPage_Optional):
    height: float
    index: int
    width: float


Blend = str


class Block(t.TypedDict):
    attrs: "BlockAttrs"
    id: "BlockId"
    kind: "BlockKind"


class _BlockAttrs_Optional(t.TypedDict, total=False):
    around: t.List[t.List[str]]
    deeper: int
    label: t.Optional[str]
    language: t.Optional[str]
    only: t.List[str]
    place: t.Optional["FloatPlace"]
    revision: t.Optional["Revision"]
    unread: t.Optional[str]


class BlockAttrs(_BlockAttrs_Optional):
    continues: bool
    landscape: bool
    wide: bool


BlockId = int


class BlockKind_Paragraph(t.TypedDict):
    type: t.Literal["Paragraph"]
    value: "Paragraph"


class BlockKind_Heading(t.TypedDict):
    type: t.Literal["Heading"]
    value: "Heading"


class BlockKind_ListItem(t.TypedDict):
    type: t.Literal["ListItem"]
    value: "ListItem"


class BlockKind_Equation(t.TypedDict):
    type: t.Literal["Equation"]
    value: "Equation"


class BlockKind_Figure(t.TypedDict):
    type: t.Literal["Figure"]
    value: "Figure"


class BlockKind_Table(t.TypedDict):
    type: t.Literal["Table"]
    value: "Table"


class BlockKind_Code(t.TypedDict):
    type: t.Literal["Code"]
    value: "Code"


class BlockKind_Theorem(t.TypedDict):
    type: t.Literal["Theorem"]
    value: "Theorem"


class BlockKind_Quote(t.TypedDict):
    type: t.Literal["Quote"]
    value: "Quote"


class BlockKind_Styled(t.TypedDict):
    type: t.Literal["Styled"]
    value: "Styled"


class BlockKind_Answer(t.TypedDict):
    type: t.Literal["Answer"]
    value: "AnswerSpace"


class BlockKind_PageBreak(t.TypedDict):
    type: t.Literal["PageBreak"]


class BlockKind_Listing(t.TypedDict):
    type: t.Literal["Listing"]
    value: "Listing"


class BlockKind_Raw(t.TypedDict):
    type: t.Literal["Raw"]
    value: "Raw"


BlockKind = t.Union["BlockKind_Paragraph", "BlockKind_Heading", "BlockKind_ListItem", "BlockKind_Equation", "BlockKind_Figure", "BlockKind_Table", "BlockKind_Code", "BlockKind_Theorem", "BlockKind_Quote", "BlockKind_Styled", "BlockKind_Answer", "BlockKind_PageBreak", "BlockKind_Listing", "BlockKind_Raw"]


BroughtFormatting = t.Literal["Ours", "Theirs"]


class BroughtQuestions(t.TypedDict):
    blocks: t.List["BlockId"]
    count: int
    definitions: t.List[str]
    missing: t.List[str]
    notations: t.List[str]
    values: t.List[t.Tuple[str, str]]


class Call_Open_Value(t.TypedDict):
    author: str
    path: str


class Call_Open(t.TypedDict):
    type: t.Literal["Open"]
    value: "Call_Open_Value"


class Call_ChapterPath_Value(t.TypedDict):
    chapter: str
    path: str


class Call_ChapterPath(t.TypedDict):
    type: t.Literal["ChapterPath"]
    value: "Call_ChapterPath_Value"


class _Call_Create_Value_Optional(t.TypedDict, total=False):
    exam: bool
    locale: str
    template: t.Optional[str]


class Call_Create_Value(_Call_Create_Value_Optional):
    path: str
    title: str


class Call_Create(t.TypedDict):
    type: t.Literal["Create"]
    value: "Call_Create_Value"


class Call_Extensions(t.TypedDict):
    type: t.Literal["Extensions"]


class Call_SetExtension_Value(t.TypedDict):
    id: str
    on: bool


class Call_SetExtension(t.TypedDict):
    type: t.Literal["SetExtension"]
    value: "Call_SetExtension_Value"


class Call_Bases(t.TypedDict):
    type: t.Literal["Bases"]


class Call_Fonts_Value(t.TypedDict):
    session: "SessionId"


class Call_Fonts(t.TypedDict):
    type: t.Literal["Fonts"]
    value: "Call_Fonts_Value"


class Call_ComputerFonts(t.TypedDict):
    type: t.Literal["ComputerFonts"]


class Call_AddComputerFont_Value(t.TypedDict):
    family: str
    session: "SessionId"


class Call_AddComputerFont(t.TypedDict):
    type: t.Literal["AddComputerFont"]
    value: "Call_AddComputerFont_Value"


class Call_SetAuthor_Value(t.TypedDict):
    author: str
    session: "SessionId"


class Call_SetAuthor(t.TypedDict):
    type: t.Literal["SetAuthor"]
    value: "Call_SetAuthor_Value"


class Call_Speak_Value(t.TypedDict):
    language: str


class Call_Speak(t.TypedDict):
    type: t.Literal["Speak"]
    value: "Call_Speak_Value"


class Call_Close_Value(t.TypedDict):
    session: "SessionId"


class Call_Close(t.TypedDict):
    type: t.Literal["Close"]
    value: "Call_Close_Value"


class Call_Input_Value(t.TypedDict):
    input: "Input"
    session: "SessionId"


class Call_Input(t.TypedDict):
    type: t.Literal["Input"]
    value: "Call_Input_Value"


class _Call_Run_Value_Optional(t.TypedDict, total=False):
    before: t.Optional["Position"]


class Call_Run_Value(_Call_Run_Value_Optional):
    command: "Command"
    session: "SessionId"


class Call_Run(t.TypedDict):
    type: t.Literal["Run"]
    value: "Call_Run_Value"


class Call_Save_Value(t.TypedDict):
    session: "SessionId"


class Call_Save(t.TypedDict):
    type: t.Literal["Save"]
    value: "Call_Save_Value"


class Call_Reload_Value(t.TypedDict):
    session: "SessionId"


class Call_Reload(t.TypedDict):
    type: t.Literal["Reload"]
    value: "Call_Reload_Value"


class Call_ReloadChapters_Value(t.TypedDict):
    session: "SessionId"


class Call_ReloadChapters(t.TypedDict):
    type: t.Literal["ReloadChapters"]
    value: "Call_ReloadChapters_Value"


class Call_Recover_Value(t.TypedDict):
    session: "SessionId"
    take: bool


class Call_Recover(t.TypedDict):
    type: t.Literal["Recover"]
    value: "Call_Recover_Value"


class Call_ShowAll_Value(t.TypedDict):
    session: "SessionId"


class Call_ShowAll(t.TypedDict):
    type: t.Literal["ShowAll"]
    value: "Call_ShowAll_Value"


class _Call_Look_Value_Optional(t.TypedDict, total=False):
    scale: t.Optional[float]


class Call_Look_Value(_Call_Look_Value_Optional):
    first: int
    last: int
    session: "SessionId"


class Call_Look(t.TypedDict):
    type: t.Literal["Look"]
    value: "Call_Look_Value"


class Call_Now_Value(t.TypedDict):
    session: "SessionId"


class Call_Now(t.TypedDict):
    type: t.Literal["Now"]
    value: "Call_Now_Value"


class Call_LeftAt_Value(t.TypedDict):
    session: "SessionId"


class Call_LeftAt(t.TypedDict):
    type: t.Literal["LeftAt"]
    value: "Call_LeftAt_Value"


class Call_Outline_Value(t.TypedDict):
    session: "SessionId"


class Call_Outline(t.TypedDict):
    type: t.Literal["Outline"]
    value: "Call_Outline_Value"


class Call_Block_Value(t.TypedDict):
    block: "BlockId"
    session: "SessionId"


class Call_Block(t.TypedDict):
    type: t.Literal["Block"]
    value: "Call_Block_Value"


class Call_LabelHints_Value(t.TypedDict):
    block: "BlockId"
    session: "SessionId"


class Call_LabelHints(t.TypedDict):
    type: t.Literal["LabelHints"]
    value: "Call_LabelHints_Value"


class Call_LabelMarks_Value(t.TypedDict):
    first: int
    last: int
    session: "SessionId"


class Call_LabelMarks(t.TypedDict):
    type: t.Literal["LabelMarks"]
    value: "Call_LabelMarks_Value"


class Call_LeftOut_Value(t.TypedDict):
    edition: str
    first: int
    last: int
    session: "SessionId"


class Call_LeftOut(t.TypedDict):
    type: t.Literal["LeftOut"]
    value: "Call_LeftOut_Value"


class Call_Whole_Value(t.TypedDict):
    session: "SessionId"


class Call_Whole(t.TypedDict):
    type: t.Literal["Whole"]
    value: "Call_Whole_Value"


class Call_Complete_Value(t.TypedDict):
    formula: bool
    session: "SessionId"
    typed: str


class Call_Complete(t.TypedDict):
    type: t.Literal["Complete"]
    value: "Call_Complete_Value"


class Call_Summaries_Value(t.TypedDict):
    keys: t.List[str]
    session: "SessionId"


class Call_Summaries(t.TypedDict):
    type: t.Literal["Summaries"]
    value: "Call_Summaries_Value"


class Call_Source_Value(t.TypedDict):
    session: "SessionId"


class Call_Source(t.TypedDict):
    type: t.Literal["Source"]
    value: "Call_Source_Value"


class _Call_SourceView_Value_Optional(t.TypedDict, total=False):
    edition: t.Optional[str]


class Call_SourceView_Value(_Call_SourceView_Value_Optional):
    form: "SourceForm"
    session: "SessionId"


class Call_SourceView(t.TypedDict):
    type: t.Literal["SourceView"]
    value: "Call_SourceView_Value"


class Call_SetSource_Value(t.TypedDict):
    session: "SessionId"
    text: str


class Call_SetSource(t.TypedDict):
    type: t.Literal["SetSource"]
    value: "Call_SetSource_Value"


class Call_Find_Value(t.TypedDict):
    query: "Query"
    session: "SessionId"


class Call_Find(t.TypedDict):
    type: t.Literal["Find"]
    value: "Call_Find_Value"


class Call_FoundBoxes_Value(t.TypedDict):
    first: int
    last: int
    query: "Query"
    session: "SessionId"


class Call_FoundBoxes(t.TypedDict):
    type: t.Literal["FoundBoxes"]
    value: "Call_FoundBoxes_Value"


class _Call_CopyRich_Value_Optional(t.TypedDict, total=False):
    edition: t.Optional[str]


class Call_CopyRich_Value(_Call_CopyRich_Value_Optional):
    session: "SessionId"


class Call_CopyRich(t.TypedDict):
    type: t.Literal["CopyRich"]
    value: "Call_CopyRich_Value"


class Call_PasteHtml_Value(t.TypedDict):
    html: str
    session: "SessionId"


class Call_PasteHtml(t.TypedDict):
    type: t.Literal["PasteHtml"]
    value: "Call_PasteHtml_Value"


class Call_ReadLatexFormula_Value(t.TypedDict):
    latex: str


class Call_ReadLatexFormula(t.TypedDict):
    type: t.Literal["ReadLatexFormula"]
    value: "Call_ReadLatexFormula_Value"


class Call_Review_Value(t.TypedDict):
    session: "SessionId"


class Call_Review(t.TypedDict):
    type: t.Literal["Review"]
    value: "Call_Review_Value"


class Call_NextChange_Value(t.TypedDict):
    forward: bool
    session: "SessionId"


class Call_NextChange(t.TypedDict):
    type: t.Literal["NextChange"]
    value: "Call_NextChange_Value"


class Call_AddPicture_Value(t.TypedDict):
    path: str
    session: "SessionId"


class Call_AddPicture(t.TypedDict):
    type: t.Literal["AddPicture"]
    value: "Call_AddPicture_Value"


class Call_PictureSays_Value(t.TypedDict):
    file: str
    session: "SessionId"


class Call_PictureSays(t.TypedDict):
    type: t.Literal["PictureSays"]
    value: "Call_PictureSays_Value"


class Call_AddDrawing_Value(t.TypedDict):
    session: "SessionId"


class Call_AddDrawing(t.TypedDict):
    type: t.Literal["AddDrawing"]
    value: "Call_AddDrawing_Value"


class Call_OpenDrawing_Value(t.TypedDict):
    author: str
    session: "SessionId"
    source: str


class Call_OpenDrawing(t.TypedDict):
    type: t.Literal["OpenDrawing"]
    value: "Call_OpenDrawing_Value"


class Call_Refresh_Value(t.TypedDict):
    session: "SessionId"


class Call_Refresh(t.TypedDict):
    type: t.Literal["Refresh"]
    value: "Call_Refresh_Value"


class Call_UpdateNumbers_Value(t.TypedDict):
    session: "SessionId"


class Call_UpdateNumbers(t.TypedDict):
    type: t.Literal["UpdateNumbers"]
    value: "Call_UpdateNumbers_Value"


class Call_AnswerLong_Value(t.TypedDict):
    session: "SessionId"
    wait: bool


class Call_AnswerLong(t.TypedDict):
    type: t.Literal["AnswerLong"]
    value: "Call_AnswerLong_Value"


class Call_AddPictureData_Value(t.TypedDict):
    data: str
    name: str
    session: "SessionId"


class Call_AddPictureData(t.TypedDict):
    type: t.Literal["AddPictureData"]
    value: "Call_AddPictureData_Value"


class Call_Versions_Value(t.TypedDict):
    session: "SessionId"


class Call_Versions(t.TypedDict):
    type: t.Literal["Versions"]
    value: "Call_Versions_Value"


class Call_SaveVersion_Value(t.TypedDict):
    note: str
    session: "SessionId"
    signer: "Signer"


class Call_SaveVersion(t.TypedDict):
    type: t.Literal["SaveVersion"]
    value: "Call_SaveVersion_Value"


class Call_RestoreVersion_Value(t.TypedDict):
    session: "SessionId"
    signer: "Signer"
    version: "VersionId"


class Call_RestoreVersion(t.TypedDict):
    type: t.Literal["RestoreVersion"]
    value: "Call_RestoreVersion_Value"


class Call_CompareVersion_Value(t.TypedDict):
    session: "SessionId"
    version: "VersionId"


class Call_CompareVersion(t.TypedDict):
    type: t.Literal["CompareVersion"]
    value: "Call_CompareVersion_Value"


class Call_ShareWith_Value(t.TypedDict):
    place: str
    session: "SessionId"


class Call_ShareWith(t.TypedDict):
    type: t.Literal["ShareWith"]
    value: "Call_ShareWith_Value"


class Call_Send_Value(t.TypedDict):
    key: "Access"
    session: "SessionId"
    signer: "Signer"


class Call_Send(t.TypedDict):
    type: t.Literal["Send"]
    value: "Call_Send_Value"


class Call_Receive_Value(t.TypedDict):
    key: "Access"
    session: "SessionId"
    signer: "Signer"


class Call_Receive(t.TypedDict):
    type: t.Literal["Receive"]
    value: "Call_Receive_Value"


class Call_SharedName_Value(t.TypedDict):
    key: "Access"
    place: str


class Call_SharedName(t.TypedDict):
    type: t.Literal["SharedName"]
    value: "Call_SharedName_Value"


class Call_Join_Value(t.TypedDict):
    key: "Access"
    path: str
    place: str


class Call_Join(t.TypedDict):
    type: t.Literal["Join"]
    value: "Call_Join_Value"


class Call_Import_Value(t.TypedDict):
    path: str
    source: str


class Call_Import(t.TypedDict):
    type: t.Literal["Import"]
    value: "Call_Import_Value"


class Call_MergeWord_Value(t.TypedDict):
    path: str
    session: "SessionId"
    signer: "Signer"


class Call_MergeWord(t.TypedDict):
    type: t.Literal["MergeWord"]
    value: "Call_MergeWord_Value"


class Call_Choose_Value(t.TypedDict):
    difference: int
    keep: "Keep"
    session: "SessionId"


class Call_Choose(t.TypedDict):
    type: t.Literal["Choose"]
    value: "Call_Choose_Value"


class _Call_Export_Value_Optional(t.TypedDict, total=False):
    chapter_only: t.Optional[bool]
    drawings: t.Optional["DrawingsAsked"]
    edition: t.Optional[str]
    values: t.Optional[str]


class Call_Export_Value(_Call_Export_Value_Optional):
    format: "ExportFormat"
    path: str
    session: "SessionId"


class Call_Export(t.TypedDict):
    type: t.Literal["Export"]
    value: "Call_Export_Value"


class Call_KindSamples_Value(t.TypedDict):
    session: "SessionId"


class Call_KindSamples(t.TypedDict):
    type: t.Literal["KindSamples"]
    value: "Call_KindSamples_Value"


class Call_FormSamples_Value(t.TypedDict):
    reference: "Reference"
    session: "SessionId"


class Call_FormSamples(t.TypedDict):
    type: t.Literal["FormSamples"]
    value: "Call_FormSamples_Value"


class Call_Editions_Value(t.TypedDict):
    session: "SessionId"


class Call_Editions(t.TypedDict):
    type: t.Literal["Editions"]
    value: "Call_Editions_Value"


class Call_SayFormula_Value(t.TypedDict):
    formula: str
    session: "SessionId"


class Call_SayFormula(t.TypedDict):
    type: t.Literal["SayFormula"]
    value: "Call_SayFormula_Value"


class _Call_PdfCheck_Value_Optional(t.TypedDict, total=False):
    choices: "PdfChoices"


class Call_PdfCheck_Value(_Call_PdfCheck_Value_Optional):
    session: "SessionId"


class Call_PdfCheck(t.TypedDict):
    type: t.Literal["PdfCheck"]
    value: "Call_PdfCheck_Value"


class _Call_ExportPdf_Value_Optional(t.TypedDict, total=False):
    choices: "PdfChoices"


class Call_ExportPdf_Value(_Call_ExportPdf_Value_Optional):
    path: str
    session: "SessionId"


class Call_ExportPdf(t.TypedDict):
    type: t.Literal["ExportPdf"]
    value: "Call_ExportPdf_Value"


class _Call_SaveAs_Value_Optional(t.TypedDict, total=False):
    go_on: bool


class Call_SaveAs_Value(_Call_SaveAs_Value_Optional):
    path: str
    session: "SessionId"


class Call_SaveAs(t.TypedDict):
    type: t.Literal["SaveAs"]
    value: "Call_SaveAs_Value"


class Call_SaveOver_Value(t.TypedDict):
    session: "SessionId"


class Call_SaveOver(t.TypedDict):
    type: t.Literal["SaveOver"]
    value: "Call_SaveOver_Value"


class Call_OpenAddress_Value(t.TypedDict):
    address: str


class Call_OpenAddress(t.TypedDict):
    type: t.Literal["OpenAddress"]
    value: "Call_OpenAddress_Value"


class Call_OpenExported_Value(t.TypedDict):
    path: str
    show: bool


class Call_OpenExported(t.TypedDict):
    type: t.Literal["OpenExported"]
    value: "Call_OpenExported_Value"


class Call_FilesThere_Value(t.TypedDict):
    paths: t.List[str]


class Call_FilesThere(t.TypedDict):
    type: t.Literal["FilesThere"]
    value: "Call_FilesThere_Value"


class Call_Diagnosis(t.TypedDict):
    type: t.Literal["Diagnosis"]
    value: "DiagnosisCall"


class Call_Manager(t.TypedDict):
    type: t.Literal["Manager"]
    value: "ManagerCall"


class _Call_CreatePresentation_Value_Optional(t.TypedDict, total=False):
    locale: str


class Call_CreatePresentation_Value(_Call_CreatePresentation_Value_Optional):
    path: str
    theme: str
    title: str


class Call_CreatePresentation(t.TypedDict):
    type: t.Literal["CreatePresentation"]
    value: "Call_CreatePresentation_Value"


class Call_SlidesRun_Value(t.TypedDict):
    command: "SlideCommand"
    session: "SessionId"


class Call_SlidesRun(t.TypedDict):
    type: t.Literal["SlidesRun"]
    value: "Call_SlidesRun_Value"


class Call_SlidesSelect_Value(t.TypedDict):
    selection: "SlideSelection"
    session: "SessionId"


class Call_SlidesSelect(t.TypedDict):
    type: t.Literal["SlidesSelect"]
    value: "Call_SlidesSelect_Value"


class Call_SlidesInput_Value(t.TypedDict):
    input: "SlideInput"
    session: "SessionId"


class Call_SlidesInput(t.TypedDict):
    type: t.Literal["SlidesInput"]
    value: "Call_SlidesInput_Value"


class Call_SlidesUndo_Value(t.TypedDict):
    session: "SessionId"


class Call_SlidesUndo(t.TypedDict):
    type: t.Literal["SlidesUndo"]
    value: "Call_SlidesUndo_Value"


class Call_SlidesRedo_Value(t.TypedDict):
    session: "SessionId"


class Call_SlidesRedo(t.TypedDict):
    type: t.Literal["SlidesRedo"]
    value: "Call_SlidesRedo_Value"


class Call_SlidesModel_Value(t.TypedDict):
    session: "SessionId"


class Call_SlidesModel(t.TypedDict):
    type: t.Literal["SlidesModel"]
    value: "Call_SlidesModel_Value"


class _Call_SlidesCopy_Value_Optional(t.TypedDict, total=False):
    edition: t.Optional[str]


class Call_SlidesCopy_Value(_Call_SlidesCopy_Value_Optional):
    session: "SessionId"


class Call_SlidesCopy(t.TypedDict):
    type: t.Literal["SlidesCopy"]
    value: "Call_SlidesCopy_Value"


class _Call_SlidesPresent_Value_Optional(t.TypedDict, total=False):
    width: t.Optional[int]


class Call_SlidesPresent_Value(_Call_SlidesPresent_Value_Optional):
    click: int
    session: "SessionId"
    slide: "SlideId"


class Call_SlidesPresent(t.TypedDict):
    type: t.Literal["SlidesPresent"]
    value: "Call_SlidesPresent_Value"


class _Call_SlidesFitted_Value_Optional(t.TypedDict, total=False):
    slide: t.Optional["SlideId"]


class Call_SlidesFitted_Value(_Call_SlidesFitted_Value_Optional):
    session: "SessionId"
    width: int


class Call_SlidesFitted(t.TypedDict):
    type: t.Literal["SlidesFitted"]
    value: "Call_SlidesFitted_Value"


class _Call_SlidesPresentEdition_Value_Optional(t.TypedDict, total=False):
    edition: t.Optional[str]


class Call_SlidesPresentEdition_Value(_Call_SlidesPresentEdition_Value_Optional):
    session: "SessionId"


class Call_SlidesPresentEdition(t.TypedDict):
    type: t.Literal["SlidesPresentEdition"]
    value: "Call_SlidesPresentEdition_Value"


class _Call_SlidesLayers_Value_Optional(t.TypedDict, total=False):
    width: t.Optional[int]


class Call_SlidesLayers_Value(_Call_SlidesLayers_Value_Optional):
    session: "SessionId"
    slide: "SlideId"


class Call_SlidesLayers(t.TypedDict):
    type: t.Literal["SlidesLayers"]
    value: "Call_SlidesLayers_Value"


class _Call_SlidesOverview_Value_Optional(t.TypedDict, total=False):
    width: t.Optional[int]


class Call_SlidesOverview_Value(_Call_SlidesOverview_Value_Optional):
    path: str


class Call_SlidesOverview(t.TypedDict):
    type: t.Literal["SlidesOverview"]
    value: "Call_SlidesOverview_Value"


class _Call_CompareSlides_Value_Optional(t.TypedDict, total=False):
    later: t.Optional["VersionId"]
    width: t.Optional[int]


class Call_CompareSlides_Value(_Call_CompareSlides_Value_Optional):
    session: "SessionId"
    version: "VersionId"


class Call_CompareSlides(t.TypedDict):
    type: t.Literal["CompareSlides"]
    value: "Call_CompareSlides_Value"


class Call_SlidesBring_Value(t.TypedDict):
    formatting: "BroughtFormatting"
    path: str
    session: "SessionId"
    slides: t.List[int]


class Call_SlidesBring(t.TypedDict):
    type: t.Literal["SlidesBring"]
    value: "Call_SlidesBring_Value"


class _Call_LayoutPictures_Value_Optional(t.TypedDict, total=False):
    width: t.Optional[int]


class Call_LayoutPictures_Value(_Call_LayoutPictures_Value_Optional):
    session: "SessionId"
    words: "SampleWords"


class Call_LayoutPictures(t.TypedDict):
    type: t.Literal["LayoutPictures"]
    value: "Call_LayoutPictures_Value"


class Call_SlidesPictureSize_Value(t.TypedDict):
    session: "SessionId"
    source: str


class Call_SlidesPictureSize(t.TypedDict):
    type: t.Literal["SlidesPictureSize"]
    value: "Call_SlidesPictureSize_Value"


class Call_Questions_Value(t.TypedDict):
    path: str


class Call_Questions(t.TypedDict):
    type: t.Literal["Questions"]
    value: "Call_Questions_Value"


class _Call_BringQuestions_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["BlockId"]


class Call_BringQuestions_Value(_Call_BringQuestions_Value_Optional):
    path: str
    questions: t.List[int]
    session: "SessionId"


class Call_BringQuestions(t.TypedDict):
    type: t.Literal["BringQuestions"]
    value: "Call_BringQuestions_Value"


class _Call_BringDocument_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["BlockId"]
    only: t.List[str]


class Call_BringDocument_Value(_Call_BringDocument_Value_Optional):
    path: str
    session: "SessionId"


class Call_BringDocument(t.TypedDict):
    type: t.Literal["BringDocument"]
    value: "Call_BringDocument_Value"


class Call_PaperQuestions_Value(t.TypedDict):
    session: "SessionId"


class Call_PaperQuestions(t.TypedDict):
    type: t.Literal["PaperQuestions"]
    value: "Call_PaperQuestions_Value"


class Call_LayoutsApply_Value(t.TypedDict):
    path: str
    session: "SessionId"


class Call_LayoutsApply(t.TypedDict):
    type: t.Literal["LayoutsApply"]
    value: "Call_LayoutsApply_Value"


class Call_LayoutsSave_Value(t.TypedDict):
    path: str
    session: "SessionId"


class Call_LayoutsSave(t.TypedDict):
    type: t.Literal["LayoutsSave"]
    value: "Call_LayoutsSave_Value"


class _Call_CreateWithLayouts_Value_Optional(t.TypedDict, total=False):
    locale: str


class Call_CreateWithLayouts_Value(_Call_CreateWithLayouts_Value_Optional):
    layouts: str
    path: str
    title: str


class Call_CreateWithLayouts(t.TypedDict):
    type: t.Literal["CreateWithLayouts"]
    value: "Call_CreateWithLayouts_Value"


class _Call_SlidesExportPdf_Value_Optional(t.TypedDict, total=False):
    choices: "PdfChoices"
    pages: "SlidesPages"


class Call_SlidesExportPdf_Value(_Call_SlidesExportPdf_Value_Optional):
    path: str
    session: "SessionId"


class Call_SlidesExportPdf(t.TypedDict):
    type: t.Literal["SlidesExportPdf"]
    value: "Call_SlidesExportPdf_Value"


class Call_Follow_Value(t.TypedDict):
    session: "SessionId"


class Call_Follow(t.TypedDict):
    type: t.Literal["Follow"]
    value: "Call_Follow_Value"


class Call_Tell_Value(t.TypedDict):
    request: "WindowRequest"
    session: "SessionId"


class Call_Tell(t.TypedDict):
    type: t.Literal["Tell"]
    value: "Call_Tell_Value"


class Call_BibEntries_Value(t.TypedDict):
    session: "SessionId"


class Call_BibEntries(t.TypedDict):
    type: t.Literal["BibEntries"]
    value: "Call_BibEntries_Value"


class _Call_ChangeBibEntries_Value_Optional(t.TypedDict, total=False):
    file: t.Optional[str]


class Call_ChangeBibEntries_Value(_Call_ChangeBibEntries_Value_Optional):
    change: "BibChange"
    session: "SessionId"


class Call_ChangeBibEntries(t.TypedDict):
    type: t.Literal["ChangeBibEntries"]
    value: "Call_ChangeBibEntries_Value"


class _Call_MakeKey_Value_Optional(t.TypedDict, total=False):
    old: t.Optional[str]


class Call_MakeKey_Value(_Call_MakeKey_Value_Optional):
    entry: "BibEntryEdit"
    session: "SessionId"


class Call_MakeKey(t.TypedDict):
    type: t.Literal["MakeKey"]
    value: "Call_MakeKey_Value"


class Call_Library_Value(t.TypedDict):
    reload: bool
    session: "SessionId"


class Call_Library(t.TypedDict):
    type: t.Literal["Library"]
    value: "Call_Library_Value"


class _Call_ChooseLibrary_Value_Optional(t.TypedDict, total=False):
    path: t.Optional[str]


class Call_ChooseLibrary_Value(_Call_ChooseLibrary_Value_Optional):
    kind: "LibraryKind"
    session: "SessionId"


class Call_ChooseLibrary(t.TypedDict):
    type: t.Literal["ChooseLibrary"]
    value: "Call_ChooseLibrary_Value"


class Call_NotationLibrary_Value(t.TypedDict):
    reload: bool
    session: "SessionId"


class Call_NotationLibrary(t.TypedDict):
    type: t.Literal["NotationLibrary"]
    value: "Call_NotationLibrary_Value"


class Call_ChangeNotationLibrary_Value(t.TypedDict):
    change: "NotationLibraryChange"
    session: "SessionId"


class Call_ChangeNotationLibrary(t.TypedDict):
    type: t.Literal["ChangeNotationLibrary"]
    value: "Call_ChangeNotationLibrary_Value"


class Call_ChangeLibrary_Value(t.TypedDict):
    change: "LibraryChange"
    session: "SessionId"


class Call_ChangeLibrary(t.TypedDict):
    type: t.Literal["ChangeLibrary"]
    value: "Call_ChangeLibrary_Value"


class _Call_Values_Value_Optional(t.TypedDict, total=False):
    file: t.Optional[str]


class Call_Values_Value(_Call_Values_Value_Optional):
    session: "SessionId"


class Call_Values(t.TypedDict):
    type: t.Literal["Values"]
    value: "Call_Values_Value"


class _Call_ChangeValues_Value_Optional(t.TypedDict, total=False):
    file: t.Optional[str]


class Call_ChangeValues_Value(_Call_ChangeValues_Value_Optional):
    change: "ValueChange"
    session: "SessionId"


class Call_ChangeValues(t.TypedDict):
    type: t.Literal["ChangeValues"]
    value: "Call_ChangeValues_Value"


class Call_Notations_Value(t.TypedDict):
    session: "SessionId"


class Call_Notations(t.TypedDict):
    type: t.Literal["Notations"]
    value: "Call_Notations_Value"


class Call_ChangeNotations_Value(t.TypedDict):
    change: "NotationChange"
    session: "SessionId"


class Call_ChangeNotations(t.TypedDict):
    type: t.Literal["ChangeNotations"]
    value: "Call_ChangeNotations_Value"


class Call_DrawSymbols_Value(t.TypedDict):
    symbols: t.List["Spelled"]


class Call_DrawSymbols(t.TypedDict):
    type: t.Literal["DrawSymbols"]
    value: "Call_DrawSymbols_Value"


class Call_ReadPreamble_Value(t.TypedDict):
    session: "SessionId"
    text: str


class Call_ReadPreamble(t.TypedDict):
    type: t.Literal["ReadPreamble"]
    value: "Call_ReadPreamble_Value"


class Call_Suggest_Value(t.TypedDict):
    at: "SpellPlace"
    session: "SessionId"


class Call_Suggest(t.TypedDict):
    type: t.Literal["Suggest"]
    value: "Call_Suggest_Value"


class Call_NextMisspelt_Value(t.TypedDict):
    forward: bool
    session: "SessionId"


class Call_NextMisspelt(t.TypedDict):
    type: t.Literal["NextMisspelt"]
    value: "Call_NextMisspelt_Value"


Call_ReplaceWord_Value = t.TypedDict("Call_ReplaceWord_Value", {"at": "SpellPlace", "session": "SessionId", "with": str})


class Call_ReplaceWord(t.TypedDict):
    type: t.Literal["ReplaceWord"]
    value: "Call_ReplaceWord_Value"


class Call_IgnoreWordOnce_Value(t.TypedDict):
    session: "SessionId"
    word: str


class Call_IgnoreWordOnce(t.TypedDict):
    type: t.Literal["IgnoreWordOnce"]
    value: "Call_IgnoreWordOnce_Value"


class Call_IgnoreWordInDocument_Value(t.TypedDict):
    session: "SessionId"
    word: str


class Call_IgnoreWordInDocument(t.TypedDict):
    type: t.Literal["IgnoreWordInDocument"]
    value: "Call_IgnoreWordInDocument_Value"


class Call_AddWordToDictionary_Value(t.TypedDict):
    session: "SessionId"
    word: str


class Call_AddWordToDictionary(t.TypedDict):
    type: t.Literal["AddWordToDictionary"]
    value: "Call_AddWordToDictionary_Value"


class Call_SetSpelling_Value(t.TypedDict):
    on: bool
    session: "SessionId"


class Call_SetSpelling(t.TypedDict):
    type: t.Literal["SetSpelling"]
    value: "Call_SetSpelling_Value"


class Call_Languages_Value(t.TypedDict):
    session: "SessionId"


class Call_Languages(t.TypedDict):
    type: t.Literal["Languages"]
    value: "Call_Languages_Value"


class Call_Squiggles_Value(t.TypedDict):
    first: int
    last: int
    session: "SessionId"


class Call_Squiggles(t.TypedDict):
    type: t.Literal["Squiggles"]
    value: "Call_Squiggles_Value"


class Call_DictionaryFolder_Value(t.TypedDict):
    session: "SessionId"


class Call_DictionaryFolder(t.TypedDict):
    type: t.Literal["DictionaryFolder"]
    value: "Call_DictionaryFolder_Value"


class Call_Hello_Value(t.TypedDict):
    client: str
    protocol: int


class Call_Hello(t.TypedDict):
    type: t.Literal["Hello"]
    value: "Call_Hello_Value"


class Call_Schema(t.TypedDict):
    type: t.Literal["Schema"]


class Call_Batch_Value(t.TypedDict):
    calls: t.List["Call"]


class Call_Batch(t.TypedDict):
    type: t.Literal["Batch"]
    value: "Call_Batch_Value"


class Call_BeginStep_Value(t.TypedDict):
    name: str
    session: "SessionId"


class Call_BeginStep(t.TypedDict):
    type: t.Literal["BeginStep"]
    value: "Call_BeginStep_Value"


class Call_EndStep_Value(t.TypedDict):
    keep: bool
    session: "SessionId"


class Call_EndStep(t.TypedDict):
    type: t.Literal["EndStep"]
    value: "Call_EndStep_Value"


class Call_Blocks_Value(t.TypedDict):
    session: "SessionId"


class Call_Blocks(t.TypedDict):
    type: t.Literal["Blocks"]
    value: "Call_Blocks_Value"


class Call_Selection_Value(t.TypedDict):
    session: "SessionId"


class Call_Selection(t.TypedDict):
    type: t.Literal["Selection"]
    value: "Call_Selection_Value"


class Call_Settle_Value(t.TypedDict):
    session: "SessionId"


class Call_Settle(t.TypedDict):
    type: t.Literal["Settle"]
    value: "Call_Settle_Value"


class Call_LookOutside_Value(t.TypedDict):
    session: "SessionId"


class Call_LookOutside(t.TypedDict):
    type: t.Literal["LookOutside"]
    value: "Call_LookOutside_Value"


class Call_FieldHolds_Value(t.TypedDict):
    holds: bool
    session: "SessionId"


class Call_FieldHolds(t.TypedDict):
    type: t.Literal["FieldHolds"]
    value: "Call_FieldHolds_Value"


class _Call_InsertMarkdown_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["BlockId"]


class Call_InsertMarkdown_Value(_Call_InsertMarkdown_Value_Optional):
    markdown: str
    session: "SessionId"


class Call_InsertMarkdown(t.TypedDict):
    type: t.Literal["InsertMarkdown"]
    value: "Call_InsertMarkdown_Value"


class _Call_InsertBlocks_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["BlockId"]


class Call_InsertBlocks_Value(_Call_InsertBlocks_Value_Optional):
    blocks: t.List["Block"]
    session: "SessionId"


class Call_InsertBlocks(t.TypedDict):
    type: t.Literal["InsertBlocks"]
    value: "Call_InsertBlocks_Value"


class Call_PagePng_Value(t.TypedDict):
    page: int
    pixels: float
    session: "SessionId"


class Call_PagePng(t.TypedDict):
    type: t.Literal["PagePng"]
    value: "Call_PagePng_Value"


class Call_SlidesPng_Value(t.TypedDict):
    click: int
    pixels: float
    session: "SessionId"
    slide: "SlideId"


class Call_SlidesPng(t.TypedDict):
    type: t.Literal["SlidesPng"]
    value: "Call_SlidesPng_Value"


class Call_PutPicture_Value(t.TypedDict):
    data: str
    name: str
    session: "SessionId"


class Call_PutPicture(t.TypedDict):
    type: t.Literal["PutPicture"]
    value: "Call_PutPicture_Value"


class Call_Measures_Value(t.TypedDict):
    session: "SessionId"


class Call_Measures(t.TypedDict):
    type: t.Literal["Measures"]
    value: "Call_Measures_Value"


class Call_SlidesSelection_Value(t.TypedDict):
    session: "SessionId"


class Call_SlidesSelection(t.TypedDict):
    type: t.Literal["SlidesSelection"]
    value: "Call_SlidesSelection_Value"


class Call_SlideFields_Value(t.TypedDict):
    of: "FieldsOf"
    session: "SessionId"


class Call_SlideFields(t.TypedDict):
    type: t.Literal["SlideFields"]
    value: "Call_SlideFields_Value"


class Call_ChangeSlideFields_Value(t.TypedDict):
    of: "FieldsOf"
    session: "SessionId"
    set: t.Dict[str, t.Any]


class Call_ChangeSlideFields(t.TypedDict):
    type: t.Literal["ChangeSlideFields"]
    value: "Call_ChangeSlideFields_Value"


class Call_MacroList_Value(t.TypedDict):
    session: "SessionId"


class Call_MacroList(t.TypedDict):
    type: t.Literal["MacroList"]
    value: "Call_MacroList_Value"


class Call_MacroInterpreter_Value(t.TypedDict):
    session: "SessionId"


class Call_MacroInterpreter(t.TypedDict):
    type: t.Literal["MacroInterpreter"]
    value: "Call_MacroInterpreter_Value"


class Call_MacroPythons_Value(t.TypedDict):
    session: "SessionId"


class Call_MacroPythons(t.TypedDict):
    type: t.Literal["MacroPythons"]
    value: "Call_MacroPythons_Value"


class Call_GetPython_Value(t.TypedDict):
    session: "SessionId"


class Call_GetPython(t.TypedDict):
    type: t.Literal["GetPython"]
    value: "Call_GetPython_Value"


class Call_StopPython(t.TypedDict):
    type: t.Literal["StopPython"]


class Call_RemovePython(t.TypedDict):
    type: t.Literal["RemovePython"]


class _Call_SetMacroInterpreter_Value_Optional(t.TypedDict, total=False):
    for_document: bool
    path: t.Optional[str]
    session: t.Optional["SessionId"]


class Call_SetMacroInterpreter_Value(_Call_SetMacroInterpreter_Value_Optional):
    pass


class Call_SetMacroInterpreter(t.TypedDict):
    type: t.Literal["SetMacroInterpreter"]
    value: "Call_SetMacroInterpreter_Value"


class _Call_RunMacro_Value_Optional(t.TypedDict, total=False):
    language: t.Optional[str]


class Call_RunMacro_Value(_Call_RunMacro_Value_Optional):
    consent: bool
    path: str
    session: "SessionId"


class Call_RunMacro(t.TypedDict):
    type: t.Literal["RunMacro"]
    value: "Call_RunMacro_Value"


class Call_StopMacro_Value(t.TypedDict):
    session: "SessionId"


class Call_StopMacro(t.TypedDict):
    type: t.Literal["StopMacro"]
    value: "Call_StopMacro_Value"


_Call_NewMacro_Value_Optional = t.TypedDict("_Call_NewMacro_Value_Optional", {"from": t.Optional[str]}, total=False)


class Call_NewMacro_Value(_Call_NewMacro_Value_Optional):
    name: str
    scope: "MacroScope"
    session: "SessionId"


class Call_NewMacro(t.TypedDict):
    type: t.Literal["NewMacro"]
    value: "Call_NewMacro_Value"


class Call_CopyMacro_Value(t.TypedDict):
    path: str
    session: "SessionId"


class Call_CopyMacro(t.TypedDict):
    type: t.Literal["CopyMacro"]
    value: "Call_CopyMacro_Value"


class Call_AskPerson_Value(t.TypedDict):
    form: "MacroForm"
    session: "SessionId"


class Call_AskPerson(t.TypedDict):
    type: t.Literal["AskPerson"]
    value: "Call_AskPerson_Value"


class _Call_AnswerMacro_Value_Optional(t.TypedDict, total=False):
    answers: t.Optional[t.List["MacroAnswer"]]


class Call_AnswerMacro_Value(_Call_AnswerMacro_Value_Optional):
    session: "SessionId"


class Call_AnswerMacro(t.TypedDict):
    type: t.Literal["AnswerMacro"]
    value: "Call_AnswerMacro_Value"


class Call_OpenMacroFolder_Value(t.TypedDict):
    scope: "MacroScope"
    session: "SessionId"


class Call_OpenMacroFolder(t.TypedDict):
    type: t.Literal["OpenMacroFolder"]
    value: "Call_OpenMacroFolder_Value"


class Call_AnswerAssistant_Value(t.TypedDict):
    id: str
    question: int
    said: "PersonSaid"


class Call_AnswerAssistant(t.TypedDict):
    type: t.Literal["AnswerAssistant"]
    value: "Call_AnswerAssistant_Value"


class Call_StopAssistant_Value(t.TypedDict):
    id: str
    stop: bool


class Call_StopAssistant(t.TypedDict):
    type: t.Literal["StopAssistant"]
    value: "Call_StopAssistant_Value"


class _Call_SlidesProposed_Value_Optional(t.TypedDict, total=False):
    width: t.Optional[int]


class Call_SlidesProposed_Value(_Call_SlidesProposed_Value_Optional):
    session: "SessionId"
    slide: "SlideId"


class Call_SlidesProposed(t.TypedDict):
    type: t.Literal["SlidesProposed"]
    value: "Call_SlidesProposed_Value"


class Call_LayoutProposed_Value(t.TypedDict):
    proposal: int
    session: "SessionId"


class Call_LayoutProposed(t.TypedDict):
    type: t.Literal["LayoutProposed"]
    value: "Call_LayoutProposed_Value"


class Call_TalkShow_Value(t.TypedDict):
    presenting: "Presenting"
    session: "SessionId"


class Call_TalkShow(t.TypedDict):
    type: t.Literal["TalkShow"]
    value: "Call_TalkShow_Value"


class Call_TalkInk_Value(t.TypedDict):
    change: "InkChange"
    session: "SessionId"


class Call_TalkInk(t.TypedDict):
    type: t.Literal["TalkInk"]
    value: "Call_TalkInk_Value"


class Call_PdfTalk_Value(t.TypedDict):
    session: "SessionId"


class Call_PdfTalk(t.TypedDict):
    type: t.Literal["PdfTalk"]
    value: "Call_PdfTalk_Value"


class _Call_PdfPage_Value_Optional(t.TypedDict, total=False):
    width: t.Optional[int]


class Call_PdfPage_Value(_Call_PdfPage_Value_Optional):
    page: int
    part: "PagePart"
    session: "SessionId"


class Call_PdfPage(t.TypedDict):
    type: t.Literal["PdfPage"]
    value: "Call_PdfPage_Value"


class Call_PdfSetNote_Value(t.TypedDict):
    page: int
    session: "SessionId"
    text: str


class Call_PdfSetNote(t.TypedDict):
    type: t.Literal["PdfSetNote"]
    value: "Call_PdfSetNote_Value"


Call = t.Union["Call_Open", "Call_ChapterPath", "Call_Create", "Call_Extensions", "Call_SetExtension", "Call_Bases", "Call_Fonts", "Call_ComputerFonts", "Call_AddComputerFont", "Call_SetAuthor", "Call_Speak", "Call_Close", "Call_Input", "Call_Run", "Call_Save", "Call_Reload", "Call_ReloadChapters", "Call_Recover", "Call_ShowAll", "Call_Look", "Call_Now", "Call_LeftAt", "Call_Outline", "Call_Block", "Call_LabelHints", "Call_LabelMarks", "Call_LeftOut", "Call_Whole", "Call_Complete", "Call_Summaries", "Call_Source", "Call_SourceView", "Call_SetSource", "Call_Find", "Call_FoundBoxes", "Call_CopyRich", "Call_PasteHtml", "Call_ReadLatexFormula", "Call_Review", "Call_NextChange", "Call_AddPicture", "Call_PictureSays", "Call_AddDrawing", "Call_OpenDrawing", "Call_Refresh", "Call_UpdateNumbers", "Call_AnswerLong", "Call_AddPictureData", "Call_Versions", "Call_SaveVersion", "Call_RestoreVersion", "Call_CompareVersion", "Call_ShareWith", "Call_Send", "Call_Receive", "Call_SharedName", "Call_Join", "Call_Import", "Call_MergeWord", "Call_Choose", "Call_Export", "Call_KindSamples", "Call_FormSamples", "Call_Editions", "Call_SayFormula", "Call_PdfCheck", "Call_ExportPdf", "Call_SaveAs", "Call_SaveOver", "Call_OpenAddress", "Call_OpenExported", "Call_FilesThere", "Call_Diagnosis", "Call_Manager", "Call_CreatePresentation", "Call_SlidesRun", "Call_SlidesSelect", "Call_SlidesInput", "Call_SlidesUndo", "Call_SlidesRedo", "Call_SlidesModel", "Call_SlidesCopy", "Call_SlidesPresent", "Call_SlidesFitted", "Call_SlidesPresentEdition", "Call_SlidesLayers", "Call_SlidesOverview", "Call_CompareSlides", "Call_SlidesBring", "Call_LayoutPictures", "Call_SlidesPictureSize", "Call_Questions", "Call_BringQuestions", "Call_BringDocument", "Call_PaperQuestions", "Call_LayoutsApply", "Call_LayoutsSave", "Call_CreateWithLayouts", "Call_SlidesExportPdf", "Call_Follow", "Call_Tell", "Call_BibEntries", "Call_ChangeBibEntries", "Call_MakeKey", "Call_Library", "Call_ChooseLibrary", "Call_NotationLibrary", "Call_ChangeNotationLibrary", "Call_ChangeLibrary", "Call_Values", "Call_ChangeValues", "Call_Notations", "Call_ChangeNotations", "Call_DrawSymbols", "Call_ReadPreamble", "Call_Suggest", "Call_NextMisspelt", "Call_ReplaceWord", "Call_IgnoreWordOnce", "Call_IgnoreWordInDocument", "Call_AddWordToDictionary", "Call_SetSpelling", "Call_Languages", "Call_Squiggles", "Call_DictionaryFolder", "Call_Hello", "Call_Schema", "Call_Batch", "Call_BeginStep", "Call_EndStep", "Call_Blocks", "Call_Selection", "Call_Settle", "Call_LookOutside", "Call_FieldHolds", "Call_InsertMarkdown", "Call_InsertBlocks", "Call_PagePng", "Call_SlidesPng", "Call_PutPicture", "Call_Measures", "Call_SlidesSelection", "Call_SlideFields", "Call_ChangeSlideFields", "Call_MacroList", "Call_MacroInterpreter", "Call_MacroPythons", "Call_GetPython", "Call_StopPython", "Call_RemovePython", "Call_SetMacroInterpreter", "Call_RunMacro", "Call_StopMacro", "Call_NewMacro", "Call_CopyMacro", "Call_AskPerson", "Call_AnswerMacro", "Call_OpenMacroFolder", "Call_AnswerAssistant", "Call_StopAssistant", "Call_SlidesProposed", "Call_LayoutProposed", "Call_TalkShow", "Call_TalkInk", "Call_PdfTalk", "Call_PdfPage", "Call_PdfSetNote"]


class Candidate(t.TypedDict):
    detail: str
    insert: str
    label: str


Capitals = t.Literal["auto", "always", "sentence-start"]


CaptionAlign = t.Literal["auto", "one-line", "centered", "left", "justified"]


class CaptionHas(t.TypedDict):
    label: bool
    lines: bool
    position: bool
    reference: bool
    text: bool


CaptionLabel = t.Literal["auto", "word", "short", "number", "none"]


class _CaptionOptions_Optional(t.TypedDict, total=False):
    align: "CaptionAlign"
    label: "CaptionLabel"
    name: str
    plural_name: str
    position: "CaptionPosition"
    separator: "Separator"
    short_name: str
    short_plural_name: str
    size: float
    style: "NameStyle"


class CaptionOptions(_CaptionOptions_Optional):
    pass


class CaptionPlace(t.TypedDict):
    block: "BlockId"
    caret: "Caret"


CaptionPosition = t.Literal["auto", "above", "below"]


class _Captions_Optional(t.TypedDict, total=False):
    align: "CaptionAlign"
    kinds: t.Dict[str, "CaptionOptions"]
    label: "CaptionLabel"
    position: "CaptionPosition"
    separator: "Separator"
    size: float
    style: "NameStyle"


class Captions(_Captions_Optional):
    pass


class Caret(t.TypedDict):
    bottom: float
    page: int
    top: float
    x: float


class Carried(t.TypedDict):
    definitions: t.List[str]
    kept: int
    layouts: t.List[str]
    missing: t.List[str]
    notations: t.List[str]


class CellFill(t.TypedDict):
    color: "Paint"
    column: int
    row: int


class CellPlace(t.TypedDict):
    empty: bool
    header: bool
    place: "Spot"


Change = t.Literal["Inserted", "Deleted"]


class _Changes_Optional(t.TypedDict, total=False):
    color: t.Optional["Paint"]
    fill: t.Optional["Paint"]
    opacity: t.Optional[float]
    rect: t.Optional["Rect"]
    rotation: t.Optional[float]


class Changes(_Changes_Optional):
    pass


class ChaptersKept(t.TypedDict):
    all: int
    in_files: int


class _CharStyle_Optional(t.TypedDict, total=False):
    color: t.Optional["Paint"]
    highlight: t.Optional["Paint"]
    language: t.Optional[str]
    link: t.Optional[str]
    named: t.Optional[str]
    unread: t.Optional[str]


class CharStyle(_CharStyle_Optional):
    bold: bool
    code: bool
    italic: bool
    script: "Script"
    small_caps: bool
    strike: bool
    underline: bool


Choice = t.Literal["auto", "yes", "no"]


Citable = t.Literal["Entries", "InLibrary", "Nothing"]


class Citation(t.TypedDict):
    form: "CitationForm"
    items: t.List["CitationItem"]


CitationForm = t.Literal["Parenthetical", "Narrative", "YearOnly"]


class CitationItem(t.TypedDict):
    key: str
    locator: str
    prefix: str


class CitationUse(t.TypedDict):
    at: "Position"
    context: str
    key: str


class _Citations_Optional(t.TypedDict, total=False):
    style: str


class Citations(_Citations_Optional):
    pass


class Citing(t.TypedDict):
    counts: t.List[t.Tuple[str, int]]
    follows: bool
    place: "OpenPlace"
    reads_it: bool


Clear = str


class Clipboard_Slides(t.TypedDict):
    type: t.Literal["Slides"]
    value: t.List["Slide"]


class Clipboard_Elements(t.TypedDict):
    type: t.Literal["Elements"]
    value: t.List["Element"]


class Clipboard_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: t.List["SlideParagraph"]


Clipboard = t.Union["Clipboard_Slides", "Clipboard_Elements", "Clipboard_Text"]


class Code(t.TypedDict):
    caption: "Text"
    language: str
    source: str


class Color(t.TypedDict):
    blue: int
    green: int
    red: int


class _Column_Optional(t.TypedDict, total=False):
    width: t.Optional[float]


class Column(_Column_Optional):
    align: "Align"


class Command_Insert_Value(t.TypedDict):
    at: "Position"
    text: "Text"


class Command_Insert(t.TypedDict):
    type: t.Literal["Insert"]
    value: "Command_Insert_Value"


class Command_Replace_Value(t.TypedDict):
    span: "Span"
    text: "Text"


class Command_Replace(t.TypedDict):
    type: t.Literal["Replace"]
    value: "Command_Replace_Value"


class Command_Delete_Value(t.TypedDict):
    span: "Span"


class Command_Delete(t.TypedDict):
    type: t.Literal["Delete"]
    value: "Command_Delete_Value"


class Command_Restyle_Value(t.TypedDict):
    change: "StyleChange"
    span: "Span"


class Command_Restyle(t.TypedDict):
    type: t.Literal["Restyle"]
    value: "Command_Restyle_Value"


class Command_Split_Value(t.TypedDict):
    at: "Position"


class Command_Split(t.TypedDict):
    type: t.Literal["Split"]
    value: "Command_Split_Value"


class Command_JoinBackward_Value(t.TypedDict):
    block: "BlockId"


class Command_JoinBackward(t.TypedDict):
    type: t.Literal["JoinBackward"]
    value: "Command_JoinBackward_Value"


class Command_JoinForward_Value(t.TypedDict):
    block: "BlockId"


class Command_JoinForward(t.TypedDict):
    type: t.Literal["JoinForward"]
    value: "Command_JoinForward_Value"


class Command_Reshape_Value(t.TypedDict):
    block: "BlockId"
    shape: "Shape"


class Command_Reshape(t.TypedDict):
    type: t.Literal["Reshape"]
    value: "Command_Reshape_Value"


class Command_Indent_Value(t.TypedDict):
    block: "BlockId"
    deeper: bool


class Command_Indent(t.TypedDict):
    type: t.Literal["Indent"]
    value: "Command_Indent_Value"


class _Command_InsertBlock_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["BlockId"]
    deeper: t.Optional[int]


class Command_InsertBlock_Value(_Command_InsertBlock_Value_Optional):
    continues: bool
    kind: "BlockKind"


class Command_InsertBlock(t.TypedDict):
    type: t.Literal["InsertBlock"]
    value: "Command_InsertBlock_Value"


class Command_RemoveBlock_Value(t.TypedDict):
    block: "BlockId"


class Command_RemoveBlock(t.TypedDict):
    type: t.Literal["RemoveBlock"]
    value: "Command_RemoveBlock_Value"


class Command_MoveBlock_Value(t.TypedDict):
    block: "BlockId"
    direction: "Direction"


class Command_MoveBlock(t.TypedDict):
    type: t.Literal["MoveBlock"]
    value: "Command_MoveBlock_Value"


Command_DeleteBetween_Value = t.TypedDict("Command_DeleteBetween_Value", {"from": "Position", "to": "Position"})


class Command_DeleteBetween(t.TypedDict):
    type: t.Literal["DeleteBetween"]
    value: "Command_DeleteBetween_Value"


class Command_ChangeBlock_Value(t.TypedDict):
    block: "BlockId"
    kind: "BlockKind"


class Command_ChangeBlock(t.TypedDict):
    type: t.Literal["ChangeBlock"]
    value: "Command_ChangeBlock_Value"


class Command_ChangeAttrs_Value(t.TypedDict):
    attrs: "BlockAttrs"
    block: "BlockId"


class Command_ChangeAttrs(t.TypedDict):
    type: t.Literal["ChangeAttrs"]
    value: "Command_ChangeAttrs_Value"


class _Command_SetLabel_Value_Optional(t.TypedDict, total=False):
    label: t.Optional[str]
    picture: t.Optional[int]


class Command_SetLabel_Value(_Command_SetLabel_Value_Optional):
    block: "BlockId"


class Command_SetLabel(t.TypedDict):
    type: t.Literal["SetLabel"]
    value: "Command_SetLabel_Value"


class _Command_SetBlockLanguage_Value_Optional(t.TypedDict, total=False):
    language: t.Optional[str]


class Command_SetBlockLanguage_Value(_Command_SetBlockLanguage_Value_Optional):
    block: "BlockId"


class Command_SetBlockLanguage(t.TypedDict):
    type: t.Literal["SetBlockLanguage"]
    value: "Command_SetBlockLanguage_Value"


class Command_SetOnly_Value(t.TypedDict):
    blocks: t.List["BlockId"]
    only: t.List[str]


class Command_SetOnly(t.TypedDict):
    type: t.Literal["SetOnly"]
    value: "Command_SetOnly_Value"


Command_RenameTag_Value = t.TypedDict("Command_RenameTag_Value", {"from": str, "to": str})


class Command_RenameTag(t.TypedDict):
    type: t.Literal["RenameTag"]
    value: "Command_RenameTag_Value"


class Command_InsertRow_Value(t.TypedDict):
    at: int
    block: "BlockId"


class Command_InsertRow(t.TypedDict):
    type: t.Literal["InsertRow"]
    value: "Command_InsertRow_Value"


class Command_InsertColumn_Value(t.TypedDict):
    at: int
    block: "BlockId"


class Command_InsertColumn(t.TypedDict):
    type: t.Literal["InsertColumn"]
    value: "Command_InsertColumn_Value"


class Command_RemoveRow_Value(t.TypedDict):
    block: "BlockId"
    row: int


class Command_RemoveRow(t.TypedDict):
    type: t.Literal["RemoveRow"]
    value: "Command_RemoveRow_Value"


class Command_RemoveColumn_Value(t.TypedDict):
    block: "BlockId"
    column: int


class Command_RemoveColumn(t.TypedDict):
    type: t.Literal["RemoveColumn"]
    value: "Command_RemoveColumn_Value"


class Command_MergeCells_Value(t.TypedDict):
    block: "BlockId"
    merge: "Merge"


class Command_MergeCells(t.TypedDict):
    type: t.Literal["MergeCells"]
    value: "Command_MergeCells_Value"


class Command_UnmergeCells_Value(t.TypedDict):
    block: "BlockId"
    column: int
    row: int


class Command_UnmergeCells(t.TypedDict):
    type: t.Literal["UnmergeCells"]
    value: "Command_UnmergeCells_Value"


class Command_SetColumn_Value(t.TypedDict):
    block: "BlockId"
    column: int
    to: "Column"


class Command_SetColumn(t.TypedDict):
    type: t.Literal["SetColumn"]
    value: "Command_SetColumn_Value"


class Command_SetHeaderRows_Value(t.TypedDict):
    block: "BlockId"
    rows: int


class Command_SetHeaderRows(t.TypedDict):
    type: t.Literal["SetHeaderRows"]
    value: "Command_SetHeaderRows_Value"


class Command_Decide_Value(t.TypedDict):
    decision: "Decision"
    scope: "Scope"


class Command_Decide(t.TypedDict):
    type: t.Literal["Decide"]
    value: "Command_Decide_Value"


class Command_AddComment_Value(t.TypedDict):
    span: "Span"
    words: str


class Command_AddComment(t.TypedDict):
    type: t.Literal["AddComment"]
    value: "Command_AddComment_Value"


class Command_RemoveComment_Value(t.TypedDict):
    id: "CommentId"


class Command_RemoveComment(t.TypedDict):
    type: t.Literal["RemoveComment"]
    value: "Command_RemoveComment_Value"


class Command_Reply_Value(t.TypedDict):
    id: "CommentId"
    words: str


class Command_Reply(t.TypedDict):
    type: t.Literal["Reply"]
    value: "Command_Reply_Value"


class Command_SetResolved_Value(t.TypedDict):
    id: "CommentId"
    resolved: bool


class Command_SetResolved(t.TypedDict):
    type: t.Literal["SetResolved"]
    value: "Command_SetResolved_Value"


class Command_SetMetadata(t.TypedDict):
    type: t.Literal["SetMetadata"]
    value: "Metadata"


class Command_ProposeMetadata(t.TypedDict):
    type: t.Literal["ProposeMetadata"]
    value: "Metadata"


class Command_SetPictureInfo(t.TypedDict):
    type: t.Literal["SetPictureInfo"]
    value: "PictureChange"


class Command_ShowPictureCaption_Value(t.TypedDict):
    block: "BlockId"
    picture: int
    shown: bool


class Command_ShowPictureCaption(t.TypedDict):
    type: t.Literal["ShowPictureCaption"]
    value: "Command_ShowPictureCaption_Value"


class Command_SetLayout(t.TypedDict):
    type: t.Literal["SetLayout"]
    value: "Layout"


class Command_SetTracking(t.TypedDict):
    type: t.Literal["SetTracking"]
    value: bool


class Command_SetNumbersOnDemand(t.TypedDict):
    type: t.Literal["SetNumbersOnDemand"]
    value: bool


class Command_KeepInFiles_Value(t.TypedDict):
    chapters: t.List["BlockId"]


class Command_KeepInFiles(t.TypedDict):
    type: t.Literal["KeepInFiles"]
    value: "Command_KeepInFiles_Value"


class Command_KeepInMain_Value(t.TypedDict):
    chapters: t.List["BlockId"]


class Command_KeepInMain(t.TypedDict):
    type: t.Literal["KeepInMain"]
    value: "Command_KeepInMain_Value"


class Command_RenameChapterFile_Value(t.TypedDict):
    chapter: "BlockId"
    file: str


class Command_RenameChapterFile(t.TypedDict):
    type: t.Literal["RenameChapterFile"]
    value: "Command_RenameChapterFile_Value"


Command_ReplaceFound_Value = t.TypedDict("Command_ReplaceFound_Value", {"span": "Span", "with": str})


class Command_ReplaceFound(t.TypedDict):
    type: t.Literal["ReplaceFound"]
    value: "Command_ReplaceFound_Value"


Command_RenameCitations_Value = t.TypedDict("Command_RenameCitations_Value", {"from": str, "to": str})


class Command_RenameCitations(t.TypedDict):
    type: t.Literal["RenameCitations"]
    value: "Command_RenameCitations_Value"


Command_RenameNotation_Value = t.TypedDict("Command_RenameNotation_Value", {"from": str, "to": str})


class Command_RenameNotation(t.TypedDict):
    type: t.Literal["RenameNotation"]
    value: "Command_RenameNotation_Value"


Command_RenameValue_Value = t.TypedDict("Command_RenameValue_Value", {"from": str, "to": str})


class Command_RenameValue(t.TypedDict):
    type: t.Literal["RenameValue"]
    value: "Command_RenameValue_Value"


Command_ReplaceAll_Value = t.TypedDict("Command_ReplaceAll_Value", {"query": "Query", "with": str})


class Command_ReplaceAll(t.TypedDict):
    type: t.Literal["ReplaceAll"]
    value: "Command_ReplaceAll_Value"


Command_ReplaceInTitleBlock_Value = t.TypedDict("Command_ReplaceInTitleBlock_Value", {"query": "Query", "with": str})


class Command_ReplaceInTitleBlock(t.TypedDict):
    type: t.Literal["ReplaceInTitleBlock"]
    value: "Command_ReplaceInTitleBlock_Value"


Command = t.Union["Command_Insert", "Command_Replace", "Command_Delete", "Command_Restyle", "Command_Split", "Command_JoinBackward", "Command_JoinForward", "Command_Reshape", "Command_Indent", "Command_InsertBlock", "Command_RemoveBlock", "Command_MoveBlock", "Command_DeleteBetween", "Command_ChangeBlock", "Command_ChangeAttrs", "Command_SetLabel", "Command_SetBlockLanguage", "Command_SetOnly", "Command_RenameTag", "Command_InsertRow", "Command_InsertColumn", "Command_RemoveRow", "Command_RemoveColumn", "Command_MergeCells", "Command_UnmergeCells", "Command_SetColumn", "Command_SetHeaderRows", "Command_Decide", "Command_AddComment", "Command_RemoveComment", "Command_Reply", "Command_SetResolved", "Command_SetMetadata", "Command_ProposeMetadata", "Command_SetPictureInfo", "Command_ShowPictureCaption", "Command_SetLayout", "Command_SetTracking", "Command_SetNumbersOnDemand", "Command_KeepInFiles", "Command_KeepInMain", "Command_RenameChapterFile", "Command_ReplaceFound", "Command_RenameCitations", "Command_RenameNotation", "Command_RenameValue", "Command_ReplaceAll", "Command_ReplaceInTitleBlock"]


class Comment(t.TypedDict):
    id: "CommentId"
    note: "Message"
    replies: t.List["Message"]
    resolved: bool


CommentId = int


class _CommentOn_Optional(t.TypedDict, total=False):
    element: t.Optional["ElementId"]
    slide: t.Optional["SlideId"]


class CommentOn(_CommentOn_Optional):
    pass


class _Compared_Optional(t.TypedDict, total=False):
    session: t.Optional["SessionId"]


class Compared(_Compared_Optional):
    files: t.List[str]
    layout: t.List["ProposedField"]
    moved: t.List[str]
    title: t.List["TitleChange"]


class _ComparedSlide_Optional(t.TypedDict, total=False):
    page: t.Optional["PageView"]


class ComparedSlide(_ComparedSlide_Optional):
    rank: int
    title: str


class Container_Slide(t.TypedDict):
    type: t.Literal["Slide"]
    value: "SlideId"


class Container_Group(t.TypedDict):
    type: t.Literal["Group"]
    value: "ElementId"


class Container_Layout(t.TypedDict):
    type: t.Literal["Layout"]
    value: str


class Container_Theme(t.TypedDict):
    type: t.Literal["Theme"]
    value: str


Container = t.Union["Container_Slide", "Container_Group", "Container_Layout", "Container_Theme"]


class Counts(t.TypedDict):
    characters: int
    words: int


Cover = t.Literal["Nothing", "Black", "White"]


class Credit(t.TypedDict):
    author: str
    license: str
    link: str


CreditPlace = t.Literal["Hidden", "Under", "Corner", "Footer"]


class _Credits_Optional(t.TypedDict, total=False):
    size: t.Optional[float]


class Credits(_Credits_Optional):
    pass


class Crop(t.TypedDict):
    bottom: float
    left: float
    right: float
    top: float


class _CrossReferences_Optional(t.TypedDict, total=False):
    capitals: "Capitals"
    form: "ReferenceStyle"
    kinds: t.Dict[str, "ReferenceOptions"]
    links: bool
    no_break: bool
    page: "Choice"


class CrossReferences(_CrossReferences_Optional):
    pass


Dash = t.Literal["solid", "dashed", "dotted", "dash-dotted"]


Decision = t.Literal["Accept", "Reject"]


class _Delta_Optional(t.TypedDict, total=False):
    misspelt: t.Optional["Misspellings"]
    redo: t.Optional[str]
    undo: t.Optional[str]


class Delta(_Delta_Optional):
    blank: t.List["BlankPage"]
    chapters: "ChaptersKept"
    counts: "Counts"
    diagnostics: t.List["Diagnostic"]
    modified: bool
    numbers_on_demand: bool
    old_numbers: bool
    page_count: int
    pages: t.List["PageView"]
    revision: int


class DiagnosisCall_Log_Value(t.TypedDict):
    lines: t.List["WindowLine"]
    window: str


class DiagnosisCall_Log(t.TypedDict):
    type: t.Literal["Log"]
    value: "DiagnosisCall_Log_Value"


class DiagnosisCall_State(t.TypedDict):
    type: t.Literal["State"]


class DiagnosisCall_SetDebug_Value(t.TypedDict):
    on: bool


class DiagnosisCall_SetDebug(t.TypedDict):
    type: t.Literal["SetDebug"]
    value: "DiagnosisCall_SetDebug_Value"


class DiagnosisCall_Record_Value(t.TypedDict):
    on: bool


class DiagnosisCall_Record(t.TypedDict):
    type: t.Literal["Record"]
    value: "DiagnosisCall_Record_Value"


class DiagnosisCall_Text_Value(t.TypedDict):
    page: str


class DiagnosisCall_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: "DiagnosisCall_Text_Value"


class DiagnosisCall_Save_Value(t.TypedDict):
    page: str
    path: str
    pictures: bool


class DiagnosisCall_Save(t.TypedDict):
    type: t.Literal["Save"]
    value: "DiagnosisCall_Save_Value"


class DiagnosisCall_Inspect_Value(t.TypedDict):
    window: str


class DiagnosisCall_Inspect(t.TypedDict):
    type: t.Literal["Inspect"]
    value: "DiagnosisCall_Inspect_Value"


class DiagnosisCall_Seen(t.TypedDict):
    type: t.Literal["Seen"]


DiagnosisCall = t.Union["DiagnosisCall_Log", "DiagnosisCall_State", "DiagnosisCall_SetDebug", "DiagnosisCall_Record", "DiagnosisCall_Text", "DiagnosisCall_Save", "DiagnosisCall_Inspect", "DiagnosisCall_Seen"]


class DiagnosisReply_State(t.TypedDict):
    type: t.Literal["State"]
    value: "DiagnosisState"


class DiagnosisReply_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: str


DiagnosisReply = t.Union["DiagnosisReply_State", "DiagnosisReply_Text"]


class _DiagnosisState_Optional(t.TypedDict, total=False):
    log_file: t.Optional[str]
    unfinished: t.Optional["Unfinished"]


class DiagnosisState(_DiagnosisState_Optional):
    debug: bool
    pictures: int
    recording: bool
    text: bool


class _Diagnostic_Optional(t.TypedDict, total=False):
    hint: t.Optional[str]


class Diagnostic(_Diagnostic_Optional):
    code: str
    message: str
    place: "Place"
    severity: "Severity"


class _Difference_Optional(t.TypedDict, total=False):
    author: str
    date: str
    file: str
    id: int
    name: str
    of: "DifferenceOf"
    proposed: bool
    theirs: t.Optional[str]


class Difference(_Difference_Optional):
    pass


DifferenceOf = t.Literal["entry", "notation", "file", "title", "picture"]


Direction = t.Literal["Up", "Down"]


class _Done_Optional(t.TypedDict, total=False):
    caret: t.Optional["Position"]


class Done(_Done_Optional):
    revision: int


DrawingsAsked = t.Literal["Leave", "Ask", "Agreed"]


class Duplicate(t.TypedDict):
    key: str
    of: str
    reason: "DuplicateReason"


DuplicateReason = t.Literal["Key", "Doi", "Title"]


Easing = t.Literal["EaseInOut", "Linear", "EaseIn", "EaseOut"]


class _EchoDelta_Optional(t.TypedDict, total=False):
    redo: t.Optional[str]
    undo: t.Optional[str]


class EchoDelta(_EchoDelta_Optional):
    blank: t.List["BlankPage"]
    chapters: "ChaptersKept"
    modified: bool
    numbers_on_demand: bool
    old_numbers: bool
    page_count: int
    pages: t.List["PageView"]
    patches: t.List["EchoPage"]
    revision: int


class EchoPage(t.TypedDict):
    index: int
    pieces: t.List["PagePiece"]
    strips: t.List["PageStrip"]


class _Edition_Optional(t.TypedDict, total=False):
    exam: "ExamPart"
    name: str
    shows: t.List[str]
    unread: t.Dict[str, str]
    values: str


class Edition(_Edition_Optional):
    id: str


class EditionSlides(t.TypedDict):
    edition: "Edition"
    slides: t.List["SlideId"]


Effect = t.Literal["Cut", "Fade", "Push"]


class Element(t.TypedDict):
    attrs: "ElementAttrs"
    id: "ElementId"
    kind: "ElementKind"


class _ElementAttrs_Optional(t.TypedDict, total=False):
    hidden: bool
    language: t.Optional[str]
    locked: bool
    reveal: t.Optional["Reveal"]
    unread: t.Dict[str, str]


class ElementAttrs(_ElementAttrs_Optional):
    name: str
    rect: "Rect"
    rotation: float
    steps: t.List["Step"]


class _ElementFrame_Optional(t.TypedDict, total=False):
    group: t.Optional["ElementId"]


class ElementFrame(_ElementFrame_Optional):
    element: "ElementId"
    rect: "Rect"
    rotation: float


ElementId = int


class ElementKind_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: "TextBox"


class ElementKind_Picture(t.TypedDict):
    type: t.Literal["Picture"]
    value: "PictureBox"


class ElementKind_Video(t.TypedDict):
    type: t.Literal["Video"]
    value: "Video"


class ElementKind_Shape(t.TypedDict):
    type: t.Literal["Shape"]
    value: "SlideShape"


class ElementKind_Table(t.TypedDict):
    type: t.Literal["Table"]
    value: "TableBox"


class ElementKind_Formula(t.TypedDict):
    type: t.Literal["Formula"]
    value: "Formula"


class ElementKind_Typst(t.TypedDict):
    type: t.Literal["Typst"]
    value: "TypstBox"


class ElementKind_Outline(t.TypedDict):
    type: t.Literal["Outline"]
    value: "Outline"


class ElementKind_References(t.TypedDict):
    type: t.Literal["References"]
    value: "References"


class ElementKind_Credits(t.TypedDict):
    type: t.Literal["Credits"]
    value: "Credits"


class ElementKind_Symbols(t.TypedDict):
    type: t.Literal["Symbols"]
    value: "SymbolList"


class ElementKind_Group(t.TypedDict):
    type: t.Literal["Group"]
    value: "Group"


ElementKind = t.Union["ElementKind_Text", "ElementKind_Picture", "ElementKind_Video", "ElementKind_Shape", "ElementKind_Table", "ElementKind_Formula", "ElementKind_Typst", "ElementKind_Outline", "ElementKind_References", "ElementKind_Credits", "ElementKind_Symbols", "ElementKind_Group"]


class ElementsOn(t.TypedDict):
    elements: t.List[int]
    slide: int


class EntryEdit(t.TypedDict):
    arguments: int
    description: t.List["Words"]
    group: str
    keywords: t.List[str]
    kind: "EntryKind"
    long: t.List["Words"]
    name: str
    short: t.List["Words"]
    sort: str
    style: str
    symbol: t.List["Spelled"]
    units: t.List["Words"]


class EntryFiles(t.TypedDict):
    files: t.List["FileRow"]
    links: t.List["EntryLink"]


EntryKind = t.Literal["Notation", "Acronym", "Abbreviation"]


class EntryLink(t.TypedDict):
    address: str
    field: str


class EntrySummary(t.TypedDict):
    key: str
    summary: str
    title: str


class _Equation_Optional(t.TypedDict, total=False):
    aligned: bool
    alt: str
    lettered: bool


class Equation(_Equation_Optional):
    numbered: bool
    source: str


class Event_Done(t.TypedDict):
    type: t.Literal["Done"]
    value: "Done"


class Event_Refused(t.TypedDict):
    type: t.Literal["Refused"]
    value: str


class Event_Delta(t.TypedDict):
    type: t.Literal["Delta"]
    value: "Delta"


class Event_Echo(t.TypedDict):
    type: t.Literal["Echo"]
    value: "EchoDelta"


class Event_Pages(t.TypedDict):
    type: t.Literal["Pages"]
    value: t.List["PageView"]


class Event_Shown(t.TypedDict):
    type: t.Literal["Shown"]
    value: "Shown"


class Event_Saved(t.TypedDict):
    type: t.Literal["Saved"]


class Event_Outside(t.TypedDict):
    type: t.Literal["Outside"]
    value: "Outside"


class Event_ChaptersRead(t.TypedDict):
    type: t.Literal["ChaptersRead"]
    value: t.List[str]


class Event_SlideDelta(t.TypedDict):
    type: t.Literal["SlideDelta"]
    value: "SlideDelta"


class Event_SlideShown(t.TypedDict):
    type: t.Literal["SlideShown"]
    value: "SlideShown"


class Event_Presenting(t.TypedDict):
    type: t.Literal["Presenting"]
    value: "Presenting"


class Event_Ink(t.TypedDict):
    type: t.Literal["Ink"]
    value: "InkChange"


class Event_Library(t.TypedDict):
    type: t.Literal["Library"]
    value: "LibraryKind"


class Event_Macro(t.TypedDict):
    type: t.Literal["Macro"]
    value: "MacroEvent"


class Event_Assistant(t.TypedDict):
    type: t.Literal["Assistant"]
    value: "AssistantState"


class Event_Window(t.TypedDict):
    type: t.Literal["Window"]
    value: "WindowRequest"


class Event_Closed(t.TypedDict):
    type: t.Literal["Closed"]


class Event_FileChanged(t.TypedDict):
    type: t.Literal["FileChanged"]
    value: t.List[str]


class Event_LeftBehind(t.TypedDict):
    type: t.Literal["LeftBehind"]
    value: t.List[str]


class Event_MadeAgain(t.TypedDict):
    type: t.Literal["MadeAgain"]
    value: str


class Event_TakesLong(t.TypedDict):
    type: t.Literal["TakesLong"]
    value: bool


Event = t.Union["Event_Done", "Event_Refused", "Event_Delta", "Event_Echo", "Event_Pages", "Event_Shown", "Event_Saved", "Event_Outside", "Event_ChaptersRead", "Event_SlideDelta", "Event_SlideShown", "Event_Presenting", "Event_Ink", "Event_Library", "Event_Macro", "Event_Assistant", "Event_Window", "Event_Closed", "Event_FileChanged", "Event_LeftBehind", "Event_MadeAgain", "Event_TakesLong"]


class _ExamPart_Optional(t.TypedDict, total=False):
    answers: "Answers"
    question_text: bool


class ExamPart(_ExamPart_Optional):
    pass


ExportForm = t.Literal["Bibtex", "BibtexWhole", "Notations", "LatexPreamble", "TypstModule", "LatexTable", "TypstTable"]


ExportFormat = t.Literal["TypstProject", "Latex", "Pandoc", "Word", "PowerPoint", "Svg", "Png"]


class _Extension_Optional(t.TypedDict, total=False):
    problem: t.Optional[str]


class Extension(_Extension_Optional):
    author: str
    description: str
    folder: str
    id: str
    is_on: bool
    license: str
    macros: t.List["MacroEntry"]
    name: str
    scope: "ExtensionScope"
    templates: t.List["TemplateEntry"]
    translated: t.Dict[str, "InLanguage"]
    version: str


ExtensionScope = t.Literal["Decker", "Person", "Document"]


class Field_SlideNumber(t.TypedDict):
    type: t.Literal["SlideNumber"]


class Field_Date(t.TypedDict):
    type: t.Literal["Date"]


class Field_Footer(t.TypedDict):
    type: t.Literal["Footer"]
    value: str


Field = t.Union["Field_SlideNumber", "Field_Date", "Field_Footer"]


class FieldChange(t.TypedDict):
    path: t.List[str]
    value: t.Any


class _FieldProposal_Optional(t.TypedDict, total=False):
    now: str


class FieldProposal(_FieldProposal_Optional):
    name: str
    value: str


class Fielded_Layout(t.TypedDict):
    type: t.Literal["Layout"]
    value: str


class Fielded_Theme(t.TypedDict):
    type: t.Literal["Theme"]
    value: str


class Fielded_Content(t.TypedDict):
    type: t.Literal["Content"]


class Fielded_Attributes(t.TypedDict):
    type: t.Literal["Attributes"]


Fielded = t.Union["Fielded_Layout", "Fielded_Theme", "Fielded_Content", "Fielded_Attributes"]


class FieldsOf_Slide(t.TypedDict):
    type: t.Literal["Slide"]
    value: "SlideId"


class FieldsOf_Element(t.TypedDict):
    type: t.Literal["Element"]
    value: "ElementId"


FieldsOf = t.Union["FieldsOf_Slide", "FieldsOf_Element"]


class _Figure_Optional(t.TypedDict, total=False):
    width: t.Optional[float]


class Figure(_Figure_Optional):
    caption: "Text"
    pictures: t.List["Picture"]


class _Figures_Optional(t.TypedDict, total=False):
    bottom: bool
    top: bool


class Figures(_Figures_Optional):
    pass


FileDate = str


class _FileMetadata_Optional(t.TypedDict, total=False):
    anonymous: bool
    authors: t.Optional[t.List[str]]
    date: "FileDate"
    keywords: t.Optional[t.List[str]]
    subject: str
    title: t.Optional[str]
    unread: t.Dict[str, str]


class FileMetadata(_FileMetadata_Optional):
    pass


class FilePlan(t.TypedDict):
    missing: int
    moves: t.List[t.Tuple[str, str]]


class FileRow(t.TypedDict):
    file: "AttachedFile"
    place: str
    state: "FileState"


class FileRule(t.TypedDict):
    folder: str
    kept: bool
    moves: bool
    name: str
    subfolder: str


FileState = t.Literal["Opens", "Shown", "Missing", "Web"]


class FilesFiled(t.TypedDict):
    count: int
    failed: t.List[str]


Filing = t.Literal["Store", "Rename"]


FloatPlace = t.Literal["here", "top", "bottom", "nearest", "page"]


class Focus(t.TypedDict):
    keyword: str
    text: str


class _Followed_Optional(t.TypedDict, total=False):
    edition: t.Optional[str]
    presenting: t.Optional["Presenting"]


class Followed(_Followed_Optional):
    ink: t.List["PlaceInk"]
    kind: "OpenedKind"
    path: str


class FormSample(t.TypedDict):
    form: "ReferenceForm"
    printed: str


class _Formula_Optional(t.TypedDict, total=False):
    alt: str
    color: t.Optional["Paint"]
    size: t.Optional[float]


class Formula(_Formula_Optional):
    source: str


class FoundAgain(t.TypedDict):
    block: "BlockId"
    section: str


class FoundChange(t.TypedDict):
    scope: "Scope"
    wrapped: bool


class FoundMisspelt(t.TypedDict):
    end: "Position"
    start: "Position"
    wrapped: bool


class Group(t.TypedDict):
    elements: t.List["Element"]


class GroupRow(t.TypedDict):
    key: str
    title: t.List["Words"]


class _Heading_Optional(t.TypedDict, total=False):
    file: t.Optional[str]
    section_language: t.Optional[str]


class Heading(_Heading_Optional):
    appendix: bool
    level: int
    numbered: bool
    text: "Text"


class _Headings_Optional(t.TypedDict, total=False):
    above: "Length"
    below: "Length"
    bold: bool
    chapters: bool
    font: str
    keep_figure: bool
    numbered: bool
    numbering: str
    own_number_only: bool
    sizes: t.List["Length"]


class Headings(_Headings_Optional):
    pass


class _Heads_Optional(t.TypedDict, total=False):
    center: str
    left: str
    right: str


class Heads(_Heads_Optional):
    pass


class ImportItem(t.TypedDict):
    entry: "EntryEdit"
    replace: bool


class ImportReport(t.TypedDict):
    added: t.List[str]
    duplicates: t.List["Duplicate"]
    renamed: t.List[t.Tuple[str, str]]


class _InLanguage_Optional(t.TypedDict, total=False):
    description: str
    name: str


class InLanguage(_InLanguage_Optional):
    pass


IndentFirst = t.Literal["auto", "always", "never"]


class IndexMark(t.TypedDict):
    entry: t.List[str]


class InkChange(t.TypedDict):
    edit: "InkEdit"
    place: "InkPlace"


class InkEdit_Start(t.TypedDict):
    type: t.Literal["Start"]
    value: "InkStroke"


class InkEdit_Extend(t.TypedDict):
    type: t.Literal["Extend"]
    value: t.List["InkPoint"]


class InkEdit_Undo(t.TypedDict):
    type: t.Literal["Undo"]


class InkEdit_Erase(t.TypedDict):
    type: t.Literal["Erase"]
    value: int


class InkEdit_Clear(t.TypedDict):
    type: t.Literal["Clear"]


InkEdit = t.Union["InkEdit_Start", "InkEdit_Extend", "InkEdit_Undo", "InkEdit_Erase", "InkEdit_Clear"]


class InkPlace_Slide(t.TypedDict):
    type: t.Literal["Slide"]
    value: "SlideId"


class InkPlace_Page(t.TypedDict):
    type: t.Literal["Page"]
    value: int


InkPlace = t.Union["InkPlace_Slide", "InkPlace_Page"]


InkPoint = t.Tuple[int, int, int]


class InkStroke(t.TypedDict):
    color: str
    points: t.List["InkPoint"]
    tool: "InkTool"
    width: int


InkTool = t.Literal["Pen", "Highlighter"]


class _Inline_Optional(t.TypedDict, total=False):
    revision: t.Optional["Revision"]
    unread: t.Optional[str]


class Inline(_Inline_Optional):
    comments: t.List[int]
    kind: "InlineKind"


class InlineKind_Run(t.TypedDict):
    type: t.Literal["Run"]
    value: "Run"


class InlineKind_Math(t.TypedDict):
    type: t.Literal["Math"]
    value: "Math"


class InlineKind_Note(t.TypedDict):
    type: t.Literal["Note"]
    value: "Note"


class InlineKind_Citation(t.TypedDict):
    type: t.Literal["Citation"]
    value: "Citation"


class InlineKind_Reference(t.TypedDict):
    type: t.Literal["Reference"]
    value: "Reference"


class InlineKind_IndexMark(t.TypedDict):
    type: t.Literal["IndexMark"]
    value: "IndexMark"


class InlineKind_Acronym(t.TypedDict):
    type: t.Literal["Acronym"]
    value: "Acronym"


class InlineKind_LineBreak(t.TypedDict):
    type: t.Literal["LineBreak"]


InlineKind = t.Union["InlineKind_Run", "InlineKind_Math", "InlineKind_Note", "InlineKind_Citation", "InlineKind_Reference", "InlineKind_IndexMark", "InlineKind_Acronym", "InlineKind_LineBreak"]


class Input_Begin(t.TypedDict):
    type: t.Literal["Begin"]


class Input_Key_Value(t.TypedDict):
    extend: bool
    key: "Key"
    word: bool


class Input_Key(t.TypedDict):
    type: t.Literal["Key"]
    value: "Input_Key_Value"


class Input_Type(t.TypedDict):
    type: t.Literal["Type"]
    value: str


class Input_Click_Value(t.TypedDict):
    count: int
    extend: bool
    page: int
    x: float
    y: float


class Input_Click(t.TypedDict):
    type: t.Literal["Click"]
    value: "Input_Click_Value"


class Input_Drag_Value(t.TypedDict):
    page: int
    x: float
    y: float


class Input_Drag(t.TypedDict):
    type: t.Literal["Drag"]
    value: "Input_Drag_Value"


class Input_SelectAll(t.TypedDict):
    type: t.Literal["SelectAll"]


class Input_Style(t.TypedDict):
    type: t.Literal["Style"]
    value: "StyleChange"


class Input_Select(t.TypedDict):
    type: t.Literal["Select"]
    value: "Selection"


class Input_Put(t.TypedDict):
    type: t.Literal["Put"]
    value: "Text"


class Input_PutNote(t.TypedDict):
    type: t.Literal["PutNote"]


class Input_Paste_Value(t.TypedDict):
    source: bool
    text: str


class Input_Paste(t.TypedDict):
    type: t.Literal["Paste"]
    value: "Input_Paste_Value"


class Input_PasteBlocks_Value(t.TypedDict):
    blocks: t.List["BlockKind"]


class Input_PasteBlocks(t.TypedDict):
    type: t.Literal["PasteBlocks"]
    value: "Input_PasteBlocks_Value"


class Input_Complete_Value(t.TypedDict):
    back: int
    offer: "Offer"


class Input_Complete(t.TypedDict):
    type: t.Literal["Complete"]
    value: "Input_Complete_Value"


class Input_SetAtom(t.TypedDict):
    type: t.Literal["SetAtom"]
    value: "InlineKind"


class Input_PutBlock(t.TypedDict):
    type: t.Literal["PutBlock"]
    value: "BlockKind"


class Input_Shape(t.TypedDict):
    type: t.Literal["Shape"]
    value: "Shape"


class Input_SetOnly(t.TypedDict):
    type: t.Literal["SetOnly"]
    value: t.List[str]


class Input_Undo(t.TypedDict):
    type: t.Literal["Undo"]


class Input_Redo(t.TypedDict):
    type: t.Literal["Redo"]


Input = t.Union["Input_Begin", "Input_Key", "Input_Type", "Input_Click", "Input_Drag", "Input_SelectAll", "Input_Style", "Input_Select", "Input_Put", "Input_PutNote", "Input_Paste", "Input_PasteBlocks", "Input_Complete", "Input_SetAtom", "Input_PutBlock", "Input_Shape", "Input_SetOnly", "Input_Undo", "Input_Redo"]


class _Interpreter_Optional(t.TypedDict, total=False):
    kind: t.Optional["PythonKind"]
    path: t.Optional[str]
    problem: t.Optional[str]
    version: t.Optional[str]


class Interpreter(_Interpreter_Optional):
    chosen: bool
    for_document: bool
    name: str


Keep = t.Literal["Mine", "Theirs", "Both"]


class KeptPicture(t.TypedDict):
    differ: t.List["PictureField"]
    file: str
    how: "Taking"


Key = t.Literal["Left", "Right", "Up", "Down", "LineStart", "LineEnd", "DocumentStart", "DocumentEnd", "Backspace", "Delete", "Enter", "Tab", "Escape"]


KeyClash = t.Literal["TitleWord", "Letter"]


class KeyRule(t.TypedDict):
    clash: "KeyClash"
    pattern: str


class KeywordCount(t.TypedDict):
    count: int
    keyword: str


class KindSample(t.TypedDict):
    has: "CaptionHas"
    head: str
    key: str
    name: str
    reference: str
    references: str
    separator: str
    style: "NameStyle"
    words: str


class LabelHints(t.TypedDict):
    block: str
    panels: t.List[str]


class _LabelMark_Optional(t.TypedDict, total=False):
    panel: t.Optional[int]


class LabelMark(_LabelMark_Optional):
    index: bool
    margin: float
    name: str
    page: int
    right: bool
    selection: "Selection"
    top: float


class _LanguageUse_Optional(t.TypedDict, total=False):
    source: t.Optional[str]


class LanguageUse(_LanguageUse_Optional):
    document: bool
    has_dictionary: bool
    tag: str


class _LatexClass_Optional(t.TypedDict, total=False):
    name: str
    options: t.List[str]
    preamble: str


class LatexClass(_LatexClass_Optional):
    pass


class _LatexFormula_Optional(t.TypedDict, total=False):
    label: t.Optional[str]


class LatexFormula(_LatexFormula_Optional):
    display: bool
    numbered: bool
    source: str


LayerPicture = t.TypedDict("LayerPicture", {"from": int, "size": "Size", "svg": str})


class _Layout_Optional(t.TypedDict, total=False):
    base: str
    base_version: int
    captions: "Captions"
    citations: "Citations"
    figures: "Figures"
    headings: "Headings"
    lists: "Lists"
    notes: "Notes"
    numbering: "Numbering"
    output: "Output"
    page: "Page"
    references: "CrossReferences"
    running: "Running"
    symbols: "Symbols"
    tables: "Tables"
    text: "TextOptions"
    unread: t.Dict[str, str]


class Layout(_Layout_Optional):
    pass


class _LayoutPicture_Optional(t.TypedDict, total=False):
    page: t.Optional["PageView"]


class LayoutPicture(_LayoutPicture_Optional):
    name: str


class _LayoutProposal_Optional(t.TypedDict, total=False):
    author: str
    changes: t.List["ProposedField"]
    date: str
    id: int
    label: str


class LayoutProposal(_LayoutProposal_Optional):
    pass


Length = str


class _LevelStyle_Optional(t.TypedDict, total=False):
    color: t.Optional["Paint"]
    mark: t.Optional[str]
    size: t.Optional[float]


class LevelStyle(_LevelStyle_Optional):
    pass


LibraryChange_RenameKeyword_Value = t.TypedDict("LibraryChange_RenameKeyword_Value", {"from": str, "to": str})


class LibraryChange_RenameKeyword(t.TypedDict):
    type: t.Literal["RenameKeyword"]
    value: "LibraryChange_RenameKeyword_Value"


class LibraryChange_DeleteKeyword_Value(t.TypedDict):
    keyword: str


class LibraryChange_DeleteKeyword(t.TypedDict):
    type: t.Literal["DeleteKeyword"]
    value: "LibraryChange_DeleteKeyword_Value"


class LibraryChange_SetKeywords_Value(t.TypedDict):
    key: str
    keywords: t.List[str]


class LibraryChange_SetKeywords(t.TypedDict):
    type: t.Literal["SetKeywords"]
    value: "LibraryChange_SetKeywords_Value"


class LibraryChange_Send_Value(t.TypedDict):
    keys: t.List[str]


class LibraryChange_Send(t.TypedDict):
    type: t.Literal["Send"]
    value: "LibraryChange_Send_Value"


LibraryChange = t.Union["LibraryChange_RenameKeyword", "LibraryChange_DeleteKeyword", "LibraryChange_SetKeywords", "LibraryChange_Send"]


class LibraryChanged(t.TypedDict):
    count: int


class LibraryEntry(t.TypedDict):
    authors: t.List[str]
    differs: bool
    in_document: bool
    key: str
    keywords: t.List[str]
    kind: str
    summary: str
    title: str
    year: str


LibraryKind = t.Literal["Bibliography", "Notations", "Pictures"]


class LibraryNotation(t.TypedDict):
    description: str
    differs: bool
    group: str
    in_document: bool
    keywords: t.List[str]
    kind: "EntryKind"
    name: str
    summary: str


class LibraryPictures(t.TypedDict):
    keywords: t.List["KeywordCount"]
    pictures: t.List["PictureRow"]


class LibraryProposal(t.TypedDict):
    by: str
    id: int
    what: "ProposalKind"
    why: str


class _LibraryState_Optional(t.TypedDict, total=False):
    error: t.Optional[str]
    redo: t.Optional[str]
    undo: t.Optional[str]


class LibraryState(_LibraryState_Optional):
    kind: "LibraryKind"
    old_encoding: bool
    path: str
    revision: int


class _LibraryView_Optional(t.TypedDict, total=False):
    error: t.Optional[str]
    path: t.Optional[str]


class LibraryView(_LibraryView_Optional):
    entries: t.List["LibraryEntry"]
    keywords: t.List["KeywordCount"]
    similar: t.List[t.List[str]]


LineLevel = t.Literal["Error", "Warn", "Info", "Debug", "Trace"]


class LinkTarget_Page(t.TypedDict):
    type: t.Literal["Page"]
    value: int


class LinkTarget_Address(t.TypedDict):
    type: t.Literal["Address"]
    value: str


LinkTarget = t.Union["LinkTarget_Page", "LinkTarget_Address"]


class _ListItem_Optional(t.TypedDict, total=False):
    start: t.Optional[int]


class ListItem(_ListItem_Optional):
    level: int
    ordered: bool
    text: "Text"


ListOrder = t.Literal["listed", "alphabetical", "first-use"]


Listing = t.Literal["Contents", "Figures", "Tables", "Codes", "Index", "Symbols", "Acronyms", "Bibliography", "Credits"]


class _Lists_Optional(t.TypedDict, total=False):
    numbering: str


class Lists(_Lists_Optional):
    pass


class MacroAnswer_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: str


class MacroAnswer_Number(t.TypedDict):
    type: t.Literal["Number"]
    value: float


class MacroAnswer_Check(t.TypedDict):
    type: t.Literal["Check"]
    value: bool


class MacroAnswer_Chosen(t.TypedDict):
    type: t.Literal["Chosen"]
    value: t.List[int]


MacroAnswer = t.Union["MacroAnswer_Text", "MacroAnswer_Number", "MacroAnswer_Check", "MacroAnswer_Chosen"]


class MacroCode(t.TypedDict):
    name: str
    text: str


class _MacroConsent_Optional(t.TypedDict, total=False):
    extension: t.Optional[str]


class MacroConsent(_MacroConsent_Optional):
    folder: str
    name: str
    others: t.List["MacroCode"]
    path: str
    text: str


class _MacroEnd_Optional(t.TypedDict, total=False):
    line: t.Optional[int]


class MacroEnd(_MacroEnd_Optional):
    changed: bool
    message: str
    outcome: "MacroOutcome"
    restored: bool


class _MacroEntry_Optional(t.TypedDict, total=False):
    key: t.Optional[str]


class MacroEntry(_MacroEntry_Optional):
    description: str
    file: str
    is_outdated: bool
    name: str
    path: str
    scope: "MacroScope"
    translated: t.Dict[str, "InLanguage"]
    trusted: bool


class MacroEvent_Started_Value(t.TypedDict):
    name: str


class MacroEvent_Started(t.TypedDict):
    type: t.Literal["Started"]
    value: "MacroEvent_Started_Value"


class MacroEvent_Output_Value(t.TypedDict):
    error: bool
    text: str


class MacroEvent_Output(t.TypedDict):
    type: t.Literal["Output"]
    value: "MacroEvent_Output_Value"


class MacroEvent_GettingPython_Value(t.TypedDict):
    done: int
    total: int


class MacroEvent_GettingPython(t.TypedDict):
    type: t.Literal["GettingPython"]
    value: "MacroEvent_GettingPython_Value"


class MacroEvent_Asks(t.TypedDict):
    type: t.Literal["Asks"]
    value: "MacroForm"


class MacroEvent_Finished(t.TypedDict):
    type: t.Literal["Finished"]
    value: "MacroEnd"


MacroEvent = t.Union["MacroEvent_Started", "MacroEvent_Output", "MacroEvent_GettingPython", "MacroEvent_Asks", "MacroEvent_Finished"]


class MacroExample(t.TypedDict):
    description: str
    id: str
    name: str


class MacroField(t.TypedDict):
    help: str
    kind: "MacroFieldKind"
    label: str


class MacroFieldKind_Text_Value(t.TypedDict):
    may_be_empty: bool
    value: str


class MacroFieldKind_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: "MacroFieldKind_Text_Value"


class _MacroFieldKind_Number_Value_Optional(t.TypedDict, total=False):
    least: t.Optional[float]
    most: t.Optional[float]
    value: t.Optional[float]


class MacroFieldKind_Number_Value(_MacroFieldKind_Number_Value_Optional):
    whole: bool


class MacroFieldKind_Number(t.TypedDict):
    type: t.Literal["Number"]
    value: "MacroFieldKind_Number_Value"


class MacroFieldKind_Check_Value(t.TypedDict):
    value: bool


class MacroFieldKind_Check(t.TypedDict):
    type: t.Literal["Check"]
    value: "MacroFieldKind_Check_Value"


class MacroFieldKind_Choice_Value(t.TypedDict):
    chosen: t.List[int]
    options: t.List["MacroOption"]
    several: bool


class MacroFieldKind_Choice(t.TypedDict):
    type: t.Literal["Choice"]
    value: "MacroFieldKind_Choice_Value"


class MacroFieldKind_Path_Value(t.TypedDict):
    of: "MacroPath"
    value: str


class MacroFieldKind_Path(t.TypedDict):
    type: t.Literal["Path"]
    value: "MacroFieldKind_Path_Value"


MacroFieldKind = t.Union["MacroFieldKind_Text", "MacroFieldKind_Number", "MacroFieldKind_Check", "MacroFieldKind_Choice", "MacroFieldKind_Path"]


class MacroForm(t.TypedDict):
    fields: t.List["MacroField"]
    title: str


class _MacroList_Optional(t.TypedDict, total=False):
    asking: t.Optional["MacroForm"]
    person_folder: t.Optional[str]
    python: t.Optional[str]
    running: t.Optional[str]


class MacroList(_MacroList_Optional):
    document_folder: str
    examples: t.List["MacroExample"]
    extensions: t.List["Extension"]
    macros: t.List["MacroEntry"]


class MacroOption(t.TypedDict):
    about: str
    name: str


MacroOutcome = t.Literal["Done", "Failed", "Aborted", "Stopped"]


MacroPath = t.Literal["Document", "NewDocument", "Folder"]


class _MacroReview_Optional(t.TypedDict, total=False):
    entry: t.Optional["EntryEdit"]


class MacroReview(_MacroReview_Optional):
    arguments: int
    body: str
    name: str
    reason: str
    status: "ReviewStatus"
    typst: str


MacroScope = t.Literal["Person", "Document", "Extension"]


class _ManagerCall_Open_Value_Optional(t.TypedDict, total=False):
    path: t.Optional[str]


class ManagerCall_Open_Value(_ManagerCall_Open_Value_Optional):
    kind: "LibraryKind"


class ManagerCall_Open(t.TypedDict):
    type: t.Literal["Open"]
    value: "ManagerCall_Open_Value"


class ManagerCall_Create_Value(t.TypedDict):
    kind: "LibraryKind"
    path: str


class ManagerCall_Create(t.TypedDict):
    type: t.Literal["Create"]
    value: "ManagerCall_Create_Value"


class _ManagerCall_Choose_Value_Optional(t.TypedDict, total=False):
    path: t.Optional[str]


class ManagerCall_Choose_Value(_ManagerCall_Choose_Value_Optional):
    kind: "LibraryKind"


class ManagerCall_Choose(t.TypedDict):
    type: t.Literal["Choose"]
    value: "ManagerCall_Choose_Value"


class ManagerCall_State_Value(t.TypedDict):
    session: "SessionId"


class ManagerCall_State(t.TypedDict):
    type: t.Literal["State"]
    value: "ManagerCall_State_Value"


class ManagerCall_Step_Value(t.TypedDict):
    back: bool
    session: "SessionId"


class ManagerCall_Step(t.TypedDict):
    type: t.Literal["Step"]
    value: "ManagerCall_Step_Value"


class ManagerCall_Export_Value(t.TypedDict):
    form: "ExportForm"
    names: t.List[str]
    path: str
    session: "SessionId"


class ManagerCall_Export(t.TypedDict):
    type: t.Literal["Export"]
    value: "ManagerCall_Export_Value"


class ManagerCall_ExportText_Value(t.TypedDict):
    form: "ExportForm"
    names: t.List[str]
    session: "SessionId"


class ManagerCall_ExportText(t.TypedDict):
    type: t.Literal["ExportText"]
    value: "ManagerCall_ExportText_Value"


class ManagerCall_Pictures_Value(t.TypedDict):
    session: "SessionId"


class ManagerCall_Pictures(t.TypedDict):
    type: t.Literal["Pictures"]
    value: "ManagerCall_Pictures_Value"


class ManagerCall_ChangePictures_Value(t.TypedDict):
    change: "PictureLibraryChange"
    session: "SessionId"


class ManagerCall_ChangePictures(t.TypedDict):
    type: t.Literal["ChangePictures"]
    value: "ManagerCall_ChangePictures_Value"


class ManagerCall_SmallPicture_Value(t.TypedDict):
    file: str
    session: "SessionId"


class ManagerCall_SmallPicture(t.TypedDict):
    type: t.Literal["SmallPicture"]
    value: "ManagerCall_SmallPicture_Value"


class _ManagerCall_KeepPicture_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]


class ManagerCall_KeepPicture_Value(_ManagerCall_KeepPicture_Value_Optional):
    path: str
    session: "SessionId"


class ManagerCall_KeepPicture(t.TypedDict):
    type: t.Literal["KeepPicture"]
    value: "ManagerCall_KeepPicture_Value"


class _ManagerCall_KeepPictureData_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]


class ManagerCall_KeepPictureData_Value(_ManagerCall_KeepPictureData_Value_Optional):
    data: str
    name: str
    session: "SessionId"


class ManagerCall_KeepPictureData(t.TypedDict):
    type: t.Literal["KeepPictureData"]
    value: "ManagerCall_KeepPictureData_Value"


class ManagerCall_SendPicture_Value(t.TypedDict):
    clash: "OnClash"
    file: str
    session: "SessionId"
    texts: "TextsHere"


class ManagerCall_SendPicture(t.TypedDict):
    type: t.Literal["SendPicture"]
    value: "ManagerCall_SendPicture_Value"


class ManagerCall_ReadFile_Value(t.TypedDict):
    path: str


class ManagerCall_ReadFile(t.TypedDict):
    type: t.Literal["ReadFile"]
    value: "ManagerCall_ReadFile_Value"


class ManagerCall_Formatted_Value(t.TypedDict):
    keys: t.List[str]
    session: "SessionId"
    style: str


class ManagerCall_Formatted(t.TypedDict):
    type: t.Literal["Formatted"]
    value: "ManagerCall_Formatted_Value"


class _ManagerCall_TakePaper_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]


class ManagerCall_TakePaper_Value(_ManagerCall_TakePaper_Value_Optional):
    path: str
    session: "SessionId"


class ManagerCall_TakePaper(t.TypedDict):
    type: t.Literal["TakePaper"]
    value: "ManagerCall_TakePaper_Value"


class _ManagerCall_TakePaperData_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]


class ManagerCall_TakePaperData_Value(_ManagerCall_TakePaperData_Value_Optional):
    data: str
    name: str
    session: "SessionId"


class ManagerCall_TakePaperData(t.TypedDict):
    type: t.Literal["TakePaperData"]
    value: "ManagerCall_TakePaperData_Value"


class _ManagerCall_AttachFile_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]


class ManagerCall_AttachFile_Value(_ManagerCall_AttachFile_Value_Optional):
    key: str
    path: str
    session: "SessionId"


class ManagerCall_AttachFile(t.TypedDict):
    type: t.Literal["AttachFile"]
    value: "ManagerCall_AttachFile_Value"


class _ManagerCall_AttachFileData_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]


class ManagerCall_AttachFileData_Value(_ManagerCall_AttachFileData_Value_Optional):
    data: str
    key: str
    name: str
    session: "SessionId"


class ManagerCall_AttachFileData(t.TypedDict):
    type: t.Literal["AttachFileData"]
    value: "ManagerCall_AttachFileData_Value"


class ManagerCall_Dropped_Value(t.TypedDict):
    paths: t.List[str]


class ManagerCall_Dropped(t.TypedDict):
    type: t.Literal["Dropped"]
    value: "ManagerCall_Dropped_Value"


class ManagerCall_Files_Value(t.TypedDict):
    key: str
    session: "SessionId"


class ManagerCall_Files(t.TypedDict):
    type: t.Literal["Files"]
    value: "ManagerCall_Files_Value"


class ManagerCall_OpenAttached_Value(t.TypedDict):
    folder: bool
    key: str
    path: str
    session: "SessionId"


class ManagerCall_OpenAttached(t.TypedDict):
    type: t.Literal["OpenAttached"]
    value: "ManagerCall_OpenAttached_Value"


class ManagerCall_LocateFile_Value(t.TypedDict):
    found: str
    key: str
    path: str
    session: "SessionId"


class ManagerCall_LocateFile(t.TypedDict):
    type: t.Literal["LocateFile"]
    value: "ManagerCall_LocateFile_Value"


class ManagerCall_OpenPage_Value(t.TypedDict):
    address: str


class ManagerCall_OpenPage(t.TypedDict):
    type: t.Literal["OpenPage"]
    value: "ManagerCall_OpenPage_Value"


class ManagerCall_FilePlan_Value(t.TypedDict):
    keys: t.List[str]
    session: "SessionId"
    what: "Filing"


class ManagerCall_FilePlan(t.TypedDict):
    type: t.Literal["FilePlan"]
    value: "ManagerCall_FilePlan_Value"


class ManagerCall_FileAway_Value(t.TypedDict):
    keys: t.List[str]
    session: "SessionId"
    what: "Filing"


class ManagerCall_FileAway(t.TypedDict):
    type: t.Literal["FileAway"]
    value: "ManagerCall_FileAway_Value"


class ManagerCall_OpenPaper_Value(t.TypedDict):
    key: str
    session: "SessionId"


class ManagerCall_OpenPaper(t.TypedDict):
    type: t.Literal["OpenPaper"]
    value: "ManagerCall_OpenPaper_Value"


class ManagerCall_LookUp_Value(t.TypedDict):
    text: str


class ManagerCall_LookUp(t.TypedDict):
    type: t.Literal["LookUp"]
    value: "ManagerCall_LookUp_Value"


class ManagerCall_AllowLookUp_Value(t.TypedDict):
    allowed: bool


class ManagerCall_AllowLookUp(t.TypedDict):
    type: t.Literal["AllowLookUp"]
    value: "ManagerCall_AllowLookUp_Value"


class _ManagerCall_TakeFields_Value_Optional(t.TypedDict, total=False):
    group: t.Optional[int]
    key: t.Optional[str]
    kind: t.Optional[str]
    old: t.Optional[str]


class ManagerCall_TakeFields_Value(_ManagerCall_TakeFields_Value_Optional):
    fields: t.List["BibEntryField"]
    session: "SessionId"


class ManagerCall_TakeFields(t.TypedDict):
    type: t.Literal["TakeFields"]
    value: "ManagerCall_TakeFields_Value"


class ManagerCall_Proposals_Value(t.TypedDict):
    session: "SessionId"


class ManagerCall_Proposals(t.TypedDict):
    type: t.Literal["Proposals"]
    value: "ManagerCall_Proposals_Value"


class ManagerCall_AnswerProposal_Value(t.TypedDict):
    answer: "ProposalAnswer"
    id: int
    session: "SessionId"


class ManagerCall_AnswerProposal(t.TypedDict):
    type: t.Literal["AnswerProposal"]
    value: "ManagerCall_AnswerProposal_Value"


class ManagerCall_Options(t.TypedDict):
    type: t.Literal["Options"]


class ManagerCall_SetProfile(t.TypedDict):
    type: t.Literal["SetProfile"]
    value: "Profile"


class ManagerCall_SetKeyRule(t.TypedDict):
    type: t.Literal["SetKeyRule"]
    value: "KeyRule"


class ManagerCall_SetFileRule(t.TypedDict):
    type: t.Literal["SetFileRule"]
    value: "FileRule"


class ManagerCall_SetSigner_Value(t.TypedDict):
    name: str


class ManagerCall_SetSigner(t.TypedDict):
    type: t.Literal["SetSigner"]
    value: "ManagerCall_SetSigner_Value"


class _ManagerCall_SetLanguage_Value_Optional(t.TypedDict, total=False):
    language: t.Optional[str]


class ManagerCall_SetLanguage_Value(_ManagerCall_SetLanguage_Value_Optional):
    pass


class ManagerCall_SetLanguage(t.TypedDict):
    type: t.Literal["SetLanguage"]
    value: "ManagerCall_SetLanguage_Value"


class _ManagerCall_SetNewLanguage_Value_Optional(t.TypedDict, total=False):
    language: t.Optional[str]


class ManagerCall_SetNewLanguage_Value(_ManagerCall_SetNewLanguage_Value_Optional):
    pass


class ManagerCall_SetNewLanguage(t.TypedDict):
    type: t.Literal["SetNewLanguage"]
    value: "ManagerCall_SetNewLanguage_Value"


class ManagerCall_NewKeys_Value(t.TypedDict):
    keys: t.List[str]
    session: "SessionId"


class ManagerCall_NewKeys(t.TypedDict):
    type: t.Literal["NewKeys"]
    value: "ManagerCall_NewKeys_Value"


class _ManagerCall_CitedIn_Value_Optional(t.TypedDict, total=False):
    also: t.Optional[str]


class ManagerCall_CitedIn_Value(_ManagerCall_CitedIn_Value_Optional):
    keys: t.List[str]
    session: "SessionId"


class ManagerCall_CitedIn(t.TypedDict):
    type: t.Literal["CitedIn"]
    value: "ManagerCall_CitedIn_Value"


class ManagerCall_FollowKeys_Value(t.TypedDict):
    place: str
    renamed: t.List[t.Tuple[str, str]]


class ManagerCall_FollowKeys(t.TypedDict):
    type: t.Literal["FollowKeys"]
    value: "ManagerCall_FollowKeys_Value"


class ManagerCall_Places(t.TypedDict):
    type: t.Literal["Places"]


class ManagerCall_UsedIn_Value(t.TypedDict):
    kind: "LibraryKind"
    place: str


class ManagerCall_UsedIn(t.TypedDict):
    type: t.Literal["UsedIn"]
    value: "ManagerCall_UsedIn_Value"


class ManagerCall_PictureThere_Value(t.TypedDict):
    caption: "Text"
    file: str
    session: "SessionId"


class ManagerCall_PictureThere(t.TypedDict):
    type: t.Literal["PictureThere"]
    value: "ManagerCall_PictureThere_Value"


class ManagerCall_PicturesIn_Value(t.TypedDict):
    place: str
    session: "SessionId"


class ManagerCall_PicturesIn(t.TypedDict):
    type: t.Literal["PicturesIn"]
    value: "ManagerCall_PicturesIn_Value"


class ManagerCall_Use_Value(t.TypedDict):
    clash: "OnClash"
    insert: bool
    names: t.List[str]
    place: str
    session: "SessionId"


class ManagerCall_Use(t.TypedDict):
    type: t.Literal["Use"]
    value: "ManagerCall_Use_Value"


_ManagerCall_Show_Value_Optional = t.TypedDict("_ManagerCall_Show_Value_Optional", {"from": t.Optional["SessionId"], "path": t.Optional[str]}, total=False)


class ManagerCall_Show_Value(_ManagerCall_Show_Value_Optional):
    kind: "LibraryKind"


class ManagerCall_Show(t.TypedDict):
    type: t.Literal["Show"]
    value: "ManagerCall_Show_Value"


ManagerCall = t.Union["ManagerCall_Open", "ManagerCall_Create", "ManagerCall_Choose", "ManagerCall_State", "ManagerCall_Step", "ManagerCall_Export", "ManagerCall_ExportText", "ManagerCall_Pictures", "ManagerCall_ChangePictures", "ManagerCall_SmallPicture", "ManagerCall_KeepPicture", "ManagerCall_KeepPictureData", "ManagerCall_SendPicture", "ManagerCall_ReadFile", "ManagerCall_Formatted", "ManagerCall_TakePaper", "ManagerCall_TakePaperData", "ManagerCall_AttachFile", "ManagerCall_AttachFileData", "ManagerCall_Dropped", "ManagerCall_Files", "ManagerCall_OpenAttached", "ManagerCall_LocateFile", "ManagerCall_OpenPage", "ManagerCall_FilePlan", "ManagerCall_FileAway", "ManagerCall_OpenPaper", "ManagerCall_LookUp", "ManagerCall_AllowLookUp", "ManagerCall_TakeFields", "ManagerCall_Proposals", "ManagerCall_AnswerProposal", "ManagerCall_Options", "ManagerCall_SetProfile", "ManagerCall_SetKeyRule", "ManagerCall_SetFileRule", "ManagerCall_SetSigner", "ManagerCall_SetLanguage", "ManagerCall_SetNewLanguage", "ManagerCall_NewKeys", "ManagerCall_CitedIn", "ManagerCall_FollowKeys", "ManagerCall_Places", "ManagerCall_UsedIn", "ManagerCall_PictureThere", "ManagerCall_PicturesIn", "ManagerCall_Use", "ManagerCall_Show"]


class _ManagerOptions_Optional(t.TypedDict, total=False):
    bibliography: t.Optional[str]
    language: t.Optional[str]
    new_language: t.Optional[str]
    notations: t.Optional[str]
    pictures: t.Optional[str]
    signer: t.Optional[str]


class ManagerOptions(_ManagerOptions_Optional):
    file_parts: t.List[str]
    file_patterns: t.List[t.Tuple[str, str]]
    file_rule: "FileRule"
    key_parts: t.List[str]
    key_patterns: t.List[t.Tuple[str, str]]
    key_rule: "KeyRule"
    may_look_up: bool
    profile: "Profile"
    styles: t.List[t.Tuple[str, str]]


class ManagerReply_Opened_Value(t.TypedDict):
    session: "SessionId"
    state: "LibraryState"


class ManagerReply_Opened(t.TypedDict):
    type: t.Literal["Opened"]
    value: "ManagerReply_Opened_Value"


class ManagerReply_NoLibrary(t.TypedDict):
    type: t.Literal["NoLibrary"]


class ManagerReply_State(t.TypedDict):
    type: t.Literal["State"]
    value: "LibraryState"


class ManagerReply_Pictures(t.TypedDict):
    type: t.Literal["Pictures"]
    value: "LibraryPictures"


class ManagerReply_SmallPicture(t.TypedDict):
    type: t.Literal["SmallPicture"]
    value: t.Optional[str]


class ManagerReply_PictureKept(t.TypedDict):
    type: t.Literal["PictureKept"]
    value: "KeptPicture"


class ManagerReply_PictureThere(t.TypedDict):
    type: t.Literal["PictureThere"]
    value: t.Optional["PictureThere"]


class ManagerReply_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: str


class ManagerReply_Formatted(t.TypedDict):
    type: t.Literal["Formatted"]
    value: t.List[t.Tuple[str, str]]


class _ManagerReply_PaperTaken_Value_Optional(t.TypedDict, total=False):
    taken: t.Optional[str]


class ManagerReply_PaperTaken_Value(_ManagerReply_PaperTaken_Value_Optional):
    how: "Taking"
    identified: bool
    key: str


class ManagerReply_PaperTaken(t.TypedDict):
    type: t.Literal["PaperTaken"]
    value: "ManagerReply_PaperTaken_Value"


class ManagerReply_Dropped_Value(t.TypedDict):
    files: t.List[str]
    folders: int


class ManagerReply_Dropped(t.TypedDict):
    type: t.Literal["Dropped"]
    value: "ManagerReply_Dropped_Value"


class ManagerReply_Files(t.TypedDict):
    type: t.Literal["Files"]
    value: "EntryFiles"


class ManagerReply_FilePlan(t.TypedDict):
    type: t.Literal["FilePlan"]
    value: "FilePlan"


class ManagerReply_Filed(t.TypedDict):
    type: t.Literal["Filed"]
    value: "FilesFiled"


class ManagerReply_Found(t.TypedDict):
    type: t.Literal["Found"]
    value: "BibEntryEdit"


class ManagerReply_MayNotLookUp(t.TypedDict):
    type: t.Literal["MayNotLookUp"]


class _ManagerReply_Taken_Value_Optional(t.TypedDict, total=False):
    key: t.Optional[str]
    taken: t.Optional[str]


class ManagerReply_Taken_Value(_ManagerReply_Taken_Value_Optional):
    pass


class ManagerReply_Taken(t.TypedDict):
    type: t.Literal["Taken"]
    value: "ManagerReply_Taken_Value"


class ManagerReply_Proposals(t.TypedDict):
    type: t.Literal["Proposals"]
    value: t.List["LibraryProposal"]


class ManagerReply_Options(t.TypedDict):
    type: t.Literal["Options"]
    value: "ManagerOptions"


class ManagerReply_Places(t.TypedDict):
    type: t.Literal["Places"]
    value: t.List["OpenPlace"]


class ManagerReply_Names(t.TypedDict):
    type: t.Literal["Names"]
    value: t.List[str]


class ManagerReply_Used_Value(t.TypedDict):
    clashes: t.List[str]
    credited: bool
    renamed: t.List[t.Tuple[str, str]]


class ManagerReply_Used(t.TypedDict):
    type: t.Literal["Used"]
    value: "ManagerReply_Used_Value"


class ManagerReply_NewKeys(t.TypedDict):
    type: t.Literal["NewKeys"]
    value: t.List[t.Tuple[str, str]]


class ManagerReply_Cited(t.TypedDict):
    type: t.Literal["Cited"]
    value: t.List["Citing"]


ManagerReply = t.Union["ManagerReply_Opened", "ManagerReply_NoLibrary", "ManagerReply_State", "ManagerReply_Pictures", "ManagerReply_SmallPicture", "ManagerReply_PictureKept", "ManagerReply_PictureThere", "ManagerReply_Text", "ManagerReply_Formatted", "ManagerReply_PaperTaken", "ManagerReply_Dropped", "ManagerReply_Files", "ManagerReply_FilePlan", "ManagerReply_Filed", "ManagerReply_Found", "ManagerReply_MayNotLookUp", "ManagerReply_Taken", "ManagerReply_Proposals", "ManagerReply_Options", "ManagerReply_Places", "ManagerReply_Names", "ManagerReply_Used", "ManagerReply_NewKeys", "ManagerReply_Cited"]


class _Margins_Optional(t.TypedDict, total=False):
    bottom: "Length"
    left: "Length"
    right: "Length"
    top: "Length"


class Margins(_Margins_Optional):
    pass


class Mask_Rectangle(t.TypedDict):
    type: t.Literal["Rectangle"]


class Mask_Ellipse(t.TypedDict):
    type: t.Literal["Ellipse"]


class Mask_Rounded(t.TypedDict):
    type: t.Literal["Rounded"]
    value: float


class Mask_Path(t.TypedDict):
    type: t.Literal["Path"]
    value: t.List["PathNode"]


Mask = t.Union["Mask_Rectangle", "Mask_Ellipse", "Mask_Rounded", "Mask_Path"]


class Math(t.TypedDict):
    source: str


class Measures(t.TypedDict):
    column_width: float
    columns: int
    fonts: t.List[str]
    page_height: float
    page_width: float
    size: float
    text_width: float


class Merge(t.TypedDict):
    column: int
    columns: int
    row: int
    rows: int


MergedWord = t.TypedDict("MergedWord", {"conflicts": int, "differences": int, "from": str, "moved": t.List[str], "problems": t.List["Diagnostic"], "same_sentence": int, "to_review": int, "told_apart": t.List[t.Tuple[str, str]]})


class _Message_Optional(t.TypedDict, total=False):
    unread: t.Dict[str, str]


class Message(_Message_Optional):
    author: str
    date: str
    text: str


class _Metadata_Optional(t.TypedDict, total=False):
    editions: t.List["Edition"]
    file: "FileMetadata"
    hide_authors: bool
    numbers_on_demand: bool
    pictures: t.List["PictureInfo"]
    tags: t.List["TagSettings"]
    unread: t.Dict[str, str]


class Metadata(_Metadata_Optional):
    affiliations: t.List[str]
    authors: t.List["Author"]
    bibliography: t.List[str]
    date: str
    keywords: t.List[str]
    language: str
    summary: "Text"
    title: "Text"
    track_changes: bool


class Misspellings(t.TypedDict):
    blocks: t.List["MisspeltBlock"]
    no_dictionary: t.List[str]
    whole: bool


class Misspelt(t.TypedDict):
    end: int
    part: "Part"
    start: int


class MisspeltBlock(t.TypedDict):
    block: "BlockId"
    words: t.List["Misspelt"]


class MisspeltSlide(t.TypedDict):
    slide: "SlideId"
    words: t.List["SlideMisspelt"]


NameStyle = t.Literal["auto", "plain", "bold", "italic", "small-caps", "capitals"]


class NewElement_Text(t.TypedDict):
    type: t.Literal["Text"]


class NewElement_Shape(t.TypedDict):
    type: t.Literal["Shape"]
    value: "ShapeKind"


class NewElement_Polygon(t.TypedDict):
    type: t.Literal["Polygon"]
    value: "Polygon"


class NewElement_Table_Value(t.TypedDict):
    columns: int
    rows: int


class NewElement_Table(t.TypedDict):
    type: t.Literal["Table"]
    value: "NewElement_Table_Value"


class _NewElement_Picture_Value_Optional(t.TypedDict, total=False):
    size: t.Optional["Size"]


class NewElement_Picture_Value(_NewElement_Picture_Value_Optional):
    source: str


class NewElement_Picture(t.TypedDict):
    type: t.Literal["Picture"]
    value: "NewElement_Picture_Value"


class NewElement_Video_Value(t.TypedDict):
    source: str


class NewElement_Video(t.TypedDict):
    type: t.Literal["Video"]
    value: "NewElement_Video_Value"


class NewElement_Formula_Value(t.TypedDict):
    source: str


class NewElement_Formula(t.TypedDict):
    type: t.Literal["Formula"]
    value: "NewElement_Formula_Value"


class NewElement_Typst_Value(t.TypedDict):
    source: str


class NewElement_Typst(t.TypedDict):
    type: t.Literal["Typst"]
    value: "NewElement_Typst_Value"


class NewElement_Outline(t.TypedDict):
    type: t.Literal["Outline"]


class NewElement_References(t.TypedDict):
    type: t.Literal["References"]


class NewElement_Credits(t.TypedDict):
    type: t.Literal["Credits"]


class NewElement_Symbols(t.TypedDict):
    type: t.Literal["Symbols"]


class NewElement_Kind(t.TypedDict):
    type: t.Literal["Kind"]
    value: "ElementKind"


NewElement = t.Union["NewElement_Text", "NewElement_Shape", "NewElement_Polygon", "NewElement_Table", "NewElement_Picture", "NewElement_Video", "NewElement_Formula", "NewElement_Typst", "NewElement_Outline", "NewElement_References", "NewElement_Credits", "NewElement_Symbols", "NewElement_Kind"]


class NewSlide_Outline(t.TypedDict):
    type: t.Literal["Outline"]


class NewSlide_Section(t.TypedDict):
    type: t.Literal["Section"]
    value: str


class NewSlide_References(t.TypedDict):
    type: t.Literal["References"]


class NewSlide_Credits(t.TypedDict):
    type: t.Literal["Credits"]


class NewSlide_Symbols(t.TypedDict):
    type: t.Literal["Symbols"]


NewSlide = t.Union["NewSlide_Outline", "NewSlide_Section", "NewSlide_References", "NewSlide_Credits", "NewSlide_Symbols"]


class NotCopied(t.TypedDict):
    is_dimmed: bool
    parts: int


class _NotationChange_Put_Value_Optional(t.TypedDict, total=False):
    old: t.Optional[str]
    was: t.Optional["EntryEdit"]


class NotationChange_Put_Value(_NotationChange_Put_Value_Optional):
    entry: "EntryEdit"


class NotationChange_Put(t.TypedDict):
    type: t.Literal["Put"]
    value: "NotationChange_Put_Value"


class NotationChange_Remove_Value(t.TypedDict):
    name: str


class NotationChange_Remove(t.TypedDict):
    type: t.Literal["Remove"]
    value: "NotationChange_Remove_Value"


class NotationChange_Duplicate_Value(t.TypedDict):
    name: str


class NotationChange_Duplicate(t.TypedDict):
    type: t.Literal["Duplicate"]
    value: "NotationChange_Duplicate_Value"


class _NotationChange_Move_Value_Optional(t.TypedDict, total=False):
    before: t.Optional[str]


class NotationChange_Move_Value(_NotationChange_Move_Value_Optional):
    name: str


class NotationChange_Move(t.TypedDict):
    type: t.Literal["Move"]
    value: "NotationChange_Move_Value"


class NotationChange_SetGroup_Value(t.TypedDict):
    group: str
    name: str


class NotationChange_SetGroup(t.TypedDict):
    type: t.Literal["SetGroup"]
    value: "NotationChange_SetGroup_Value"


class _NotationChange_PutGroup_Value_Optional(t.TypedDict, total=False):
    old: t.Optional[str]


class NotationChange_PutGroup_Value(_NotationChange_PutGroup_Value_Optional):
    key: str
    title: t.List["Words"]


class NotationChange_PutGroup(t.TypedDict):
    type: t.Literal["PutGroup"]
    value: "NotationChange_PutGroup_Value"


class NotationChange_SetLanguages_Value(t.TypedDict):
    languages: t.List[str]


class NotationChange_SetLanguages(t.TypedDict):
    type: t.Literal["SetLanguages"]
    value: "NotationChange_SetLanguages_Value"


class NotationChange_RemoveGroup_Value(t.TypedDict):
    key: str


class NotationChange_RemoveGroup(t.TypedDict):
    type: t.Literal["RemoveGroup"]
    value: "NotationChange_RemoveGroup_Value"


class NotationChange_Take_Value(t.TypedDict):
    insert: bool
    names: t.List[str]
    replace: bool
    text: str


class NotationChange_Take(t.TypedDict):
    type: t.Literal["Take"]
    value: "NotationChange_Take_Value"


class NotationChange_FromLibrary_Value(t.TypedDict):
    insert: bool
    names: t.List[str]
    replace: bool


class NotationChange_FromLibrary(t.TypedDict):
    type: t.Literal["FromLibrary"]
    value: "NotationChange_FromLibrary_Value"


class NotationChange_UpdateFromLibrary_Value(t.TypedDict):
    names: t.List[str]


class NotationChange_UpdateFromLibrary(t.TypedDict):
    type: t.Literal["UpdateFromLibrary"]
    value: "NotationChange_UpdateFromLibrary_Value"


class NotationChange_AddMissing(t.TypedDict):
    type: t.Literal["AddMissing"]


class NotationChange_KeepUsed(t.TypedDict):
    type: t.Literal["KeepUsed"]


class NotationChange_Import_Value(t.TypedDict):
    items: t.List["ImportItem"]


class NotationChange_Import(t.TypedDict):
    type: t.Literal["Import"]
    value: "NotationChange_Import_Value"


NotationChange = t.Union["NotationChange_Put", "NotationChange_Remove", "NotationChange_Duplicate", "NotationChange_Move", "NotationChange_SetGroup", "NotationChange_PutGroup", "NotationChange_SetLanguages", "NotationChange_RemoveGroup", "NotationChange_Take", "NotationChange_FromLibrary", "NotationChange_UpdateFromLibrary", "NotationChange_AddMissing", "NotationChange_KeepUsed", "NotationChange_Import"]


class NotationLibraryChange_Send_Value(t.TypedDict):
    names: t.List[str]


class NotationLibraryChange_Send(t.TypedDict):
    type: t.Literal["Send"]
    value: "NotationLibraryChange_Send_Value"


NotationLibraryChange = "NotationLibraryChange_Send"


class _NotationLibraryView_Optional(t.TypedDict, total=False):
    error: t.Optional[str]
    path: t.Optional[str]


class NotationLibraryView(_NotationLibraryView_Optional):
    entries: t.List["LibraryNotation"]
    groups: t.List["GroupRow"]
    keywords: t.List[str]


class _NotationRow_Optional(t.TypedDict, total=False):
    in_library: t.Optional[bool]


class NotationRow(_NotationRow_Optional):
    differs: bool
    entry: "EntryEdit"
    uses: t.List["NotationUse"]


class NotationUse(t.TypedDict):
    at: "UsePlace"
    context: str
    kind: "UseKind"
    name: str


class Notations(t.TypedDict):
    conflicts: t.List[t.List[str]]
    groups: t.List["GroupRow"]
    language: str
    languages: t.List[str]
    library_groups: t.List["GroupRow"]
    library_keywords: t.List[str]
    missing: t.List[str]
    readable: bool
    rows: t.List["NotationRow"]
    styles: t.List[str]
    undefined: t.List[str]
    unused: t.List[str]


class _NotationsChanged_Optional(t.TypedDict, total=False):
    name: t.Optional[str]


class NotationsChanged(_NotationsChanged_Optional):
    clashes: t.List[str]
    copied: t.List[str]
    count: int
    done: "Done"
    imported: t.List[str]


class Note(t.TypedDict):
    content: "Text"


class _Notes_Optional(t.TypedDict, total=False):
    endnotes: bool
    numbering: str


class Notes(_Notes_Optional):
    pass


class _Now_Optional(t.TypedDict, total=False):
    redo: t.Optional[str]
    shown: t.Optional["Shown"]
    slides: t.Optional["SlideShown"]
    undo: t.Optional[str]


class Now(_Now_Optional):
    modified: bool


class _Numbering_Optional(t.TypedDict, total=False):
    equations_by_section: bool
    equations_left: bool
    figures_by_section: bool
    roman_front_matter: bool
    roman_tables: bool


class Numbering(_Numbering_Optional):
    pass


class _Offer_Optional(t.TypedDict, total=False):
    summary: str


class Offer(_Offer_Optional):
    candidate: "Candidate"
    kind: "Offered"


Offered = t.Literal["Label", "Unlabelled", "Entry", "Acronym", "Notation", "LibraryEntry", "LibraryAcronym", "LibraryNotation"]


OnClash = t.Literal["Ask", "Replace", "KeepBoth"]


class OpenPlace(t.TypedDict):
    kind: "OpenedKind"
    name: str
    place: str


class OpenedChapter(t.TypedDict):
    file: str
    main: str


OpenedKind = t.Literal["Document", "Project", "Presentation", "Pdf"]


Order = t.Literal["Front", "Back", "Forward", "Backward"]


class _Outline_Optional(t.TypedDict, total=False):
    color: t.Optional["Paint"]
    highlight: t.Optional["Paint"]
    size: t.Optional[float]


class Outline(_Outline_Optional):
    subsections: bool


class _OutlineEntry_Optional(t.TypedDict, total=False):
    file: t.Optional[str]


class OutlineEntry(_OutlineEntry_Optional):
    block: "BlockId"
    chapter: bool
    length: int
    level: int
    title: str


class _Output_Optional(t.TypedDict, total=False):
    latex_class: "LatexClass"
    pdf_standard: str
    typst_template: str


class Output(_Output_Optional):
    pass


Outside = t.Literal["Nothing", "Companions", "Reloaded", "Chapters", "Conflict"]


class _OverviewSlide_Optional(t.TypedDict, total=False):
    page: t.Optional["PageView"]
    section: t.Optional[str]


class OverviewSlide(_OverviewSlide_Optional):
    title: str


class _Page_Optional(t.TypedDict, total=False):
    columns: int
    gutter: "Length"
    height: "Length"
    letter: bool
    margins: "Margins"
    title_page: bool
    two_sided: bool
    watermark: str
    width: "Length"


class Page(_Page_Optional):
    pass


PagePart = t.Literal["Whole", "Left", "Right"]


class PagePiece(t.TypedDict):
    bottom: float
    down: float
    left: float
    right: float
    top: float


class PageStrip(t.TypedDict):
    height: float
    left: float
    svg: str
    top: float
    width: float


class _PageView_Optional(t.TypedDict, total=False):
    label: t.Optional[str]


class PageView(_PageView_Optional):
    height: float
    index: int
    svg: str
    width: float


Paint = t.Union["Color", "Role", "Tone", "Clear", "Blend"]


class PaperQuestion(t.TypedDict):
    block: "BlockId"
    number: str
    printed: t.List["PrintedQuestion"]
    question: "Question"


class Paragraph(t.TypedDict):
    text: "Text"


class ParagraphChange_Align(t.TypedDict):
    type: t.Literal["Align"]
    value: t.Optional["Align"]


class ParagraphChange_Bullet(t.TypedDict):
    type: t.Literal["Bullet"]
    value: t.Optional[int]


class ParagraphChange_Numbers(t.TypedDict):
    type: t.Literal["Numbers"]
    value: t.Optional[str]


class ParagraphChange_Start(t.TypedDict):
    type: t.Literal["Start"]
    value: t.Optional[int]


class ParagraphChange_Mark(t.TypedDict):
    type: t.Literal["Mark"]
    value: t.Optional[str]


class ParagraphChange_Direction(t.TypedDict):
    type: t.Literal["Direction"]
    value: t.Optional[bool]


class ParagraphChange_SpaceBefore(t.TypedDict):
    type: t.Literal["SpaceBefore"]
    value: t.Optional[float]


class ParagraphChange_SpaceAfter(t.TypedDict):
    type: t.Literal["SpaceAfter"]
    value: t.Optional[float]


class ParagraphChange_LineSpacing(t.TypedDict):
    type: t.Literal["LineSpacing"]
    value: t.Optional[float]


class ParagraphChange_Size(t.TypedDict):
    type: t.Literal["Size"]
    value: t.Optional[float]


class ParagraphChange_Font(t.TypedDict):
    type: t.Literal["Font"]
    value: t.Optional[str]


ParagraphChange = t.Union["ParagraphChange_Align", "ParagraphChange_Bullet", "ParagraphChange_Numbers", "ParagraphChange_Start", "ParagraphChange_Mark", "ParagraphChange_Direction", "ParagraphChange_SpaceBefore", "ParagraphChange_SpaceAfter", "ParagraphChange_LineSpacing", "ParagraphChange_Size", "ParagraphChange_Font"]


class Part_Body(t.TypedDict):
    type: t.Literal["Body"]


class Part_Caption(t.TypedDict):
    type: t.Literal["Caption"]


class Part_Cell_Value(t.TypedDict):
    column: int
    row: int


class Part_Cell(t.TypedDict):
    type: t.Literal["Cell"]
    value: "Part_Cell_Value"


class Part_Picture(t.TypedDict):
    type: t.Literal["Picture"]
    value: int


class Part_Note_Value(t.TypedDict):
    at: int
    of: "Part"


class Part_Note(t.TypedDict):
    type: t.Literal["Note"]
    value: "Part_Note_Value"


Part = t.Union["Part_Body", "Part_Caption", "Part_Cell", "Part_Picture", "Part_Note"]


class _PathNode_Optional(t.TypedDict, total=False):
    after: t.Optional["Point"]
    before: t.Optional["Point"]


class PathNode(_PathNode_Optional):
    point: "Point"


class _PdfChoices_Optional(t.TypedDict, total=False):
    chapter: t.Optional[str]
    edition: t.Optional[str]
    hide_authors: t.Optional[bool]
    metadata: t.Optional["FileMetadata"]
    pages: str
    standard: t.Optional[str]
    tagged: bool
    values: t.Optional[str]


class PdfChoices(_PdfChoices_Optional):
    pass


class PdfLayout(t.TypedDict):
    pages: t.List["PdfPageLayout"]


class PdfLink(t.TypedDict):
    height: float
    target: "LinkTarget"
    width: float
    x: float
    y: float


class PdfPageLayout(t.TypedDict):
    height: float
    links: t.List["PdfLink"]
    width: float


class PdfTalk(t.TypedDict):
    layout: "PdfLayout"
    notes: t.List[t.Optional[str]]
    notes_file: str


PersonSaid = t.Literal["Once", "WhileRunning", "No"]


class _Picture_Optional(t.TypedDict, total=False):
    credit: "CreditPlace"
    crop: t.Optional["Crop"]
    label: t.Optional[str]
    unread: t.Optional[str]
    width: t.Optional[float]


class Picture(_Picture_Optional):
    alt: str
    caption: "Text"
    source: str


class _PictureBox_Optional(t.TypedDict, total=False):
    opacity: t.Optional[float]
    plate: t.Optional[bool]


class PictureBox(_PictureBox_Optional):
    flip_horizontal: bool
    flip_vertical: bool
    mask: "Mask"
    picture: "Picture"


class _PictureChange_Optional(t.TypedDict, total=False):
    author: t.Optional[str]
    caption: t.Optional["Text"]
    file: str
    license: t.Optional[str]
    link: t.Optional[str]
    printed: t.Optional["Text"]


class PictureChange(_PictureChange_Optional):
    pass


PictureField = t.Literal["Caption", "Credit", "License", "Link", "Alt"]


class _PictureInfo_Optional(t.TypedDict, total=False):
    unread: t.Dict[str, str]


class PictureInfo(_PictureInfo_Optional):
    caption: "Text"
    credit: "Credit"
    file: str


class PictureLibraryChange_Set_Value(t.TypedDict):
    file: str
    texts: "PictureTexts"


class PictureLibraryChange_Set(t.TypedDict):
    type: t.Literal["Set"]
    value: "PictureLibraryChange_Set_Value"


class PictureLibraryChange_Remove_Value(t.TypedDict):
    files: t.List[str]


class PictureLibraryChange_Remove(t.TypedDict):
    type: t.Literal["Remove"]
    value: "PictureLibraryChange_Remove_Value"


PictureLibraryChange = t.Union["PictureLibraryChange_Set", "PictureLibraryChange_Remove"]


class PictureRow(t.TypedDict):
    alt: str
    caption: str
    credit: str
    file: str
    keywords: t.List[str]
    license: str
    link: str
    missing: bool


class _PictureTexts_Optional(t.TypedDict, total=False):
    alt: t.Optional[str]
    caption: t.Optional[str]
    credit: t.Optional[str]
    keywords: t.Optional[t.List[str]]
    license: t.Optional[str]
    link: t.Optional[str]


class PictureTexts(_PictureTexts_Optional):
    pass


class PictureThere(t.TypedDict):
    differs: "PictureInfo"
    file: str


class Place_Document(t.TypedDict):
    type: t.Literal["Document"]


class Place_Block(t.TypedDict):
    type: t.Literal["Block"]
    value: "BlockId"


class Place_Text_Value(t.TypedDict):
    block: "BlockId"
    end: int
    part: "Part"
    start: int


class Place_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: "Place_Text_Value"


class _Place_File_Value_Optional(t.TypedDict, total=False):
    line: t.Optional[int]


class Place_File_Value(_Place_File_Value_Optional):
    name: str


class Place_File(t.TypedDict):
    type: t.Literal["File"]
    value: "Place_File_Value"


class _Place_Slide_Value_Optional(t.TypedDict, total=False):
    element: t.Optional[int]


class Place_Slide_Value(_Place_Slide_Value_Optional):
    slide: int


class Place_Slide(t.TypedDict):
    type: t.Literal["Slide"]
    value: "Place_Slide_Value"


class Place_Elements(t.TypedDict):
    type: t.Literal["Elements"]
    value: t.List["ElementsOn"]


Place = t.Union["Place_Document", "Place_Block", "Place_Text", "Place_File", "Place_Slide", "Place_Elements"]


class PlaceInk(t.TypedDict):
    place: "InkPlace"
    strokes: t.List["InkStroke"]


class _PlacedComment_Optional(t.TypedDict, total=False):
    span: t.Optional["Span"]


class PlacedComment(_PlacedComment_Optional):
    comment: "Comment"
    quoted: str


class _Placeholder_Optional(t.TypedDict, total=False):
    rect: t.Optional["Rect"]
    unread: t.Dict[str, str]


class Placeholder(_Placeholder_Optional):
    name: str
    prefix: str
    style: "PlaceholderStyle"


class _PlaceholderStyle_Optional(t.TypedDict, total=False):
    align: t.Optional["Align"]
    bold: t.Optional[bool]
    bullets: t.Optional[bool]
    color: t.Optional["Paint"]
    font: t.Optional[str]
    levels: t.List["LevelStyle"]
    line_spacing: t.Optional[float]
    mark: t.Optional[str]
    size: t.Optional[float]
    space_after: t.Optional[float]
    space_before: t.Optional[float]
    vertical: t.Optional["VerticalAlign"]


class PlaceholderStyle(_PlaceholderStyle_Optional):
    pass


Play = t.Literal["WhenShown", "OnClick"]


class Point(t.TypedDict):
    x: float
    y: float


class Pointer(t.TypedDict):
    x: int
    y: int


Polygon = t.Literal["Triangle", "Diamond", "Pentagon", "Hexagon", "Star", "Callout", "BlockArrow"]


class Position(t.TypedDict):
    block: "BlockId"
    offset: int
    part: "Part"


class _Presenting_Optional(t.TypedDict, total=False):
    pointer: t.Optional["Pointer"]


class Presenting(_Presenting_Optional):
    cover: "Cover"
    showing: "Showing"


Preset = t.Literal["Title", "Content", "Section", "TwoContents", "Comparison", "TitleOnly", "Blank"]


class _PrintedQuestion_Optional(t.TypedDict, total=False):
    points: t.Optional[float]


class PrintedQuestion(_PrintedQuestion_Optional):
    edition: str
    has_solution: bool


class Profile(t.TypedDict):
    focus: t.List["Focus"]
    text: str


class _Proposal_Optional(t.TypedDict, total=False):
    unread: t.Dict[str, str]


class Proposal(_Proposal_Optional):
    author: str
    date: str
    id: int
    label: str
    what: "Proposed"


class ProposalAnswer_Dismiss(t.TypedDict):
    type: t.Literal["Dismiss"]


class _ProposalAnswer_Fields_Value_Optional(t.TypedDict, total=False):
    key: t.Optional[str]
    kind: t.Optional[str]


class ProposalAnswer_Fields_Value(_ProposalAnswer_Fields_Value_Optional):
    fields: t.List["BibEntryField"]


class ProposalAnswer_Fields(t.TypedDict):
    type: t.Literal["Fields"]
    value: "ProposalAnswer_Fields_Value"


class ProposalAnswer_Notation(t.TypedDict):
    type: t.Literal["Notation"]
    value: "EntryEdit"


ProposalAnswer = t.Union["ProposalAnswer_Dismiss", "ProposalAnswer_Fields", "ProposalAnswer_Notation"]


class _ProposalKind_Entry_Value_Optional(t.TypedDict, total=False):
    key: t.Optional[str]
    kind: t.Optional[str]
    new_key: t.Optional[str]


class ProposalKind_Entry_Value(_ProposalKind_Entry_Value_Optional):
    fields: t.List["FieldProposal"]


class ProposalKind_Entry(t.TypedDict):
    type: t.Literal["Entry"]
    value: "ProposalKind_Entry_Value"


class _ProposalKind_Notation_Value_Optional(t.TypedDict, total=False):
    old: t.Optional[str]


class ProposalKind_Notation_Value(_ProposalKind_Notation_Value_Optional):
    entry: "EntryEdit"


class ProposalKind_Notation(t.TypedDict):
    type: t.Literal["Notation"]
    value: "ProposalKind_Notation_Value"


ProposalKind = t.Union["ProposalKind_Entry", "ProposalKind_Notation"]


class _Proposed_Add_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["SlideId"]


class Proposed_Add_Value(_Proposed_Add_Value_Optional):
    slide: "Slide"


class Proposed_Add(t.TypedDict):
    type: t.Literal["Add"]
    value: "Proposed_Add_Value"


class Proposed_Remove_Value(t.TypedDict):
    slide: "SlideId"


class Proposed_Remove(t.TypedDict):
    type: t.Literal["Remove"]
    value: "Proposed_Remove_Value"


class Proposed_Change_Value(t.TypedDict):
    before: "Slide"
    slide: "Slide"


class Proposed_Change(t.TypedDict):
    type: t.Literal["Change"]
    value: "Proposed_Change_Value"


class Proposed_Design_Value(t.TypedDict):
    changes: t.List["ProposedField"]
    name: str


class Proposed_Design(t.TypedDict):
    type: t.Literal["Design"]
    value: "Proposed_Design_Value"


class Proposed_Head_Value(t.TypedDict):
    changes: t.List["ProposedField"]


class Proposed_Head(t.TypedDict):
    type: t.Literal["Head"]
    value: "Proposed_Head_Value"


class _Proposed_Move_Value_Optional(t.TypedDict, total=False):
    after: t.Optional["SlideId"]


class Proposed_Move_Value(_Proposed_Move_Value_Optional):
    slide: "SlideId"


class Proposed_Move(t.TypedDict):
    type: t.Literal["Move"]
    value: "Proposed_Move_Value"


Proposed = t.Union["Proposed_Add", "Proposed_Remove", "Proposed_Change", "Proposed_Design", "Proposed_Head", "Proposed_Move"]


class _ProposedField_Optional(t.TypedDict, total=False):
    before: t.Any
    path: t.List[str]
    to: t.Any


class ProposedField(_ProposedField_Optional):
    pass


class ProposedLayout(t.TypedDict):
    proposal: "LayoutProposal"
    stale: bool


class Push(t.TypedDict):
    event: "Event"
    session: "SessionId"


class _PythonEntry_Optional(t.TypedDict, total=False):
    problem: t.Optional[str]
    version: t.Optional[str]


class PythonEntry(_PythonEntry_Optional):
    kind: "PythonKind"
    name: str
    path: str


PythonKind = t.Literal["Own", "Venv", "Conda", "Pyenv", "System"]


class _PythonList_Optional(t.TypedDict, total=False):
    offer: t.Optional["PythonOffer"]


class PythonList(_PythonList_Optional):
    pythons: t.List["PythonEntry"]
    removable: bool


class PythonOffer(t.TypedDict):
    size: int
    update: bool
    version: str


class Query(t.TypedDict):
    match_case: bool
    whole_words: bool
    words: str


class _Question_Optional(t.TypedDict, total=False):
    points: t.Optional[float]


class Question(_Question_Optional):
    has_solution: bool
    rank: int
    section: str
    tags: t.List[str]
    text: str
    values: t.List[str]


class Quote(t.TypedDict):
    text: "Text"


class _Raw_Optional(t.TypedDict, total=False):
    from_here: bool


class Raw(_Raw_Optional):
    latex: str
    typst: str


class _Readable_Optional(t.TypedDict, total=False):
    symbol: t.Optional["ReadableSymbol"]


class Readable(_Readable_Optional):
    lines: t.List["ReadableLine"]
    reference: str


class ReadableLine(t.TypedDict):
    name: str
    value: str


class ReadableSymbol(t.TypedDict):
    arguments: int
    latex: str
    typst: str


_Received_Optional = t.TypedDict("_Received_Optional", {"from": t.Optional[str]}, total=False)


class Received(_Received_Optional):
    conflict_files: t.List[str]
    conflicts: int
    differences: int
    moved: t.List[str]
    same_sentence: int
    to_review: int
    told_apart: t.List[t.Tuple[str, str]]


class Rect(t.TypedDict):
    height: float
    width: float
    x: float
    y: float


class _Reference_Optional(t.TypedDict, total=False):
    more: t.List[str]


class Reference(_Reference_Optional):
    form: "ReferenceForm"
    label: str


ReferenceForm = t.Literal["Auto", "Full", "Short", "Number", "Parens", "Title", "Page", "WithPage"]


class _ReferenceOptions_Optional(t.TypedDict, total=False):
    capitals: "Capitals"
    form: "ReferenceStyle"
    page: "Choice"


class ReferenceOptions(_ReferenceOptions_Optional):
    pass


ReferenceStyle = t.Literal["auto", "full", "short", "number", "parens", "title"]


class _References_Optional(t.TypedDict, total=False):
    size: t.Optional[float]


class References(_References_Optional):
    pass


class Reply_Done(t.TypedDict):
    type: t.Literal["Done"]


class Reply_Failed(t.TypedDict):
    type: t.Literal["Failed"]
    value: str


class _Reply_Opened_Value_Optional(t.TypedDict, total=False):
    chapter: t.Optional["OpenedChapter"]


class Reply_Opened_Value(_Reply_Opened_Value_Optional):
    folder: str
    kind: "OpenedKind"
    recovery: bool
    session: "SessionId"
    source_only: bool


class Reply_Opened(t.TypedDict):
    type: t.Literal["Opened"]
    value: "Reply_Opened_Value"


class Reply_Now(t.TypedDict):
    type: t.Literal["Now"]
    value: "Now"


class Reply_LeftAt(t.TypedDict):
    type: t.Literal["LeftAt"]
    value: t.Optional["FoundAgain"]


class Reply_Outline(t.TypedDict):
    type: t.Literal["Outline"]
    value: t.List["OutlineEntry"]


class Reply_PictureSays(t.TypedDict):
    type: t.Literal["PictureSays"]
    value: t.Optional["PictureInfo"]


class Reply_Block(t.TypedDict):
    type: t.Literal["Block"]
    value: t.Optional["Block"]


class Reply_LabelHints(t.TypedDict):
    type: t.Literal["LabelHints"]
    value: "LabelHints"


class Reply_LabelMarks(t.TypedDict):
    type: t.Literal["LabelMarks"]
    value: t.List["LabelMark"]


class Reply_LeftOut(t.TypedDict):
    type: t.Literal["LeftOut"]
    value: t.List["Spot"]


class Reply_Whole_Value(t.TypedDict):
    layout: "Layout"
    meta: "Metadata"


class Reply_Whole(t.TypedDict):
    type: t.Literal["Whole"]
    value: "Reply_Whole_Value"


class Reply_Offers_Value(t.TypedDict):
    citable: "Citable"
    offers: t.List["Offer"]


class Reply_Offers(t.TypedDict):
    type: t.Literal["Offers"]
    value: "Reply_Offers_Value"


class Reply_Summaries(t.TypedDict):
    type: t.Literal["Summaries"]
    value: t.List["EntrySummary"]


class Reply_Source(t.TypedDict):
    type: t.Literal["Source"]
    value: str


class Reply_SourceView(t.TypedDict):
    type: t.Literal["SourceView"]
    value: "SourceView"


class Reply_Found(t.TypedDict):
    type: t.Literal["Found"]
    value: t.List["Span"]


class Reply_FoundInSlides(t.TypedDict):
    type: t.Literal["FoundInSlides"]
    value: t.List["SlideSpan"]


class Reply_FoundBoxes(t.TypedDict):
    type: t.Literal["FoundBoxes"]
    value: t.List["Spot"]


class Reply_FoundOnSlides(t.TypedDict):
    type: t.Literal["FoundOnSlides"]
    value: t.List["SlideSquiggle"]


class Reply_CopiedRich(t.TypedDict):
    type: t.Literal["CopiedRich"]
    value: t.Optional["RichCopy"]


class Reply_Formula(t.TypedDict):
    type: t.Literal["Formula"]
    value: "LatexFormula"


class Reply_Review(t.TypedDict):
    type: t.Literal["Review"]
    value: "Review"


class Reply_NextChange(t.TypedDict):
    type: t.Literal["NextChange"]
    value: t.Optional["FoundChange"]


class Reply_Bases(t.TypedDict):
    type: t.Literal["Bases"]
    value: t.List["Layout"]


class Reply_Fonts_Value(t.TypedDict):
    math: t.List[str]
    math_folder: t.List[str]
    text: t.List[str]


class Reply_Fonts(t.TypedDict):
    type: t.Literal["Fonts"]
    value: "Reply_Fonts_Value"


class Reply_ComputerFonts(t.TypedDict):
    type: t.Literal["ComputerFonts"]
    value: t.List[str]


class Reply_Path(t.TypedDict):
    type: t.Literal["Path"]
    value: str


class Reply_FilesThere(t.TypedDict):
    type: t.Literal["FilesThere"]
    value: t.List[str]


class Reply_Versions(t.TypedDict):
    type: t.Literal["Versions"]
    value: "VersionList"


class Reply_NeedsKey(t.TypedDict):
    type: t.Literal["NeedsKey"]


class Reply_SharedName(t.TypedDict):
    type: t.Literal["SharedName"]
    value: str


class Reply_Received(t.TypedDict):
    type: t.Literal["Received"]
    value: "Received"


class Reply_Exported(t.TypedDict):
    type: t.Literal["Exported"]
    value: t.List["Diagnostic"]


class Reply_DrawingsNeedConsent(t.TypedDict):
    type: t.Literal["DrawingsNeedConsent"]
    value: t.List[str]


class Reply_FormulaSaid(t.TypedDict):
    type: t.Literal["FormulaSaid"]
    value: t.Optional[str]


class Reply_PdfCheck_Value(t.TypedDict):
    edition_names: t.Dict[str, str]
    editions: t.List["Edition"]
    problems: t.List["Diagnostic"]
    value_files: t.List[str]
    written: "WrittenMetadata"


class Reply_PdfCheck(t.TypedDict):
    type: t.Literal["PdfCheck"]
    value: "Reply_PdfCheck_Value"


class Reply_KindSamples(t.TypedDict):
    type: t.Literal["KindSamples"]
    value: t.List["KindSample"]


class Reply_FormSamples(t.TypedDict):
    type: t.Literal["FormSamples"]
    value: t.List["FormSample"]


class Reply_Editions_Value(t.TypedDict):
    editions: t.List["Edition"]
    points: t.Dict[str, float]


class Reply_Editions(t.TypedDict):
    type: t.Literal["Editions"]
    value: "Reply_Editions_Value"


class Reply_Imported(t.TypedDict):
    type: t.Literal["Imported"]
    value: t.List["Diagnostic"]


class Reply_Merged(t.TypedDict):
    type: t.Literal["Merged"]
    value: "MergedWord"


class Reply_SlidesModel(t.TypedDict):
    type: t.Literal["SlidesModel"]
    value: "SlidesModel"


class Reply_SlideFields(t.TypedDict):
    type: t.Literal["SlideFields"]
    value: t.Any


class Reply_SlidesCopied_Value(t.TypedDict):
    clipboard: "Clipboard"
    left: "NotCopied"
    plain: str


class Reply_SlidesCopied(t.TypedDict):
    type: t.Literal["SlidesCopied"]
    value: "Reply_SlidesCopied_Value"


class Reply_SlidesPage(t.TypedDict):
    type: t.Literal["SlidesPage"]
    value: t.Optional["SlidePage"]


class Reply_SlidesLayers(t.TypedDict):
    type: t.Literal["SlidesLayers"]
    value: t.Optional["SlideLayers"]


class Reply_SlidesOverview(t.TypedDict):
    type: t.Literal["SlidesOverview"]
    value: "SlidesOverview"


class Reply_Compared(t.TypedDict):
    type: t.Literal["Compared"]
    value: "Compared"


class Reply_SlidesCompared(t.TypedDict):
    type: t.Literal["SlidesCompared"]
    value: "SlidesCompared"


class Reply_LayoutPictures(t.TypedDict):
    type: t.Literal["LayoutPictures"]
    value: t.List["LayoutPicture"]


class Reply_PictureSize(t.TypedDict):
    type: t.Literal["PictureSize"]
    value: t.Optional["Size"]


class Reply_SlidesBrought(t.TypedDict):
    type: t.Literal["SlidesBrought"]
    value: "Carried"


class Reply_Questions(t.TypedDict):
    type: t.Literal["Questions"]
    value: "Bank"


class Reply_PaperQuestions(t.TypedDict):
    type: t.Literal["PaperQuestions"]
    value: t.List["PaperQuestion"]


class Reply_QuestionsBrought(t.TypedDict):
    type: t.Literal["QuestionsBrought"]
    value: "BroughtQuestions"


class Reply_Followed(t.TypedDict):
    type: t.Literal["Followed"]
    value: "Followed"


class Reply_BibEntries(t.TypedDict):
    type: t.Literal["BibEntries"]
    value: "BibEntries"


class Reply_BibEntriesChanged(t.TypedDict):
    type: t.Literal["BibEntriesChanged"]
    value: "BibEntriesChanged"


class Reply_KeyMade(t.TypedDict):
    type: t.Literal["KeyMade"]
    value: str


class Reply_Library(t.TypedDict):
    type: t.Literal["Library"]
    value: "LibraryView"


class Reply_LibraryChanged(t.TypedDict):
    type: t.Literal["LibraryChanged"]
    value: "LibraryChanged"


class Reply_NotationLibrary(t.TypedDict):
    type: t.Literal["NotationLibrary"]
    value: "NotationLibraryView"


class Reply_Notations(t.TypedDict):
    type: t.Literal["Notations"]
    value: "Notations"


class Reply_NotationsChanged(t.TypedDict):
    type: t.Literal["NotationsChanged"]
    value: "NotationsChanged"


class Reply_Values(t.TypedDict):
    type: t.Literal["Values"]
    value: "ValuesView"


class Reply_Drawn(t.TypedDict):
    type: t.Literal["Drawn"]
    value: t.List[t.Optional[str]]


class Reply_PreambleRead(t.TypedDict):
    type: t.Literal["PreambleRead"]
    value: t.List["MacroReview"]


class Reply_Suggestions(t.TypedDict):
    type: t.Literal["Suggestions"]
    value: t.Optional["Suggestion"]


class Reply_NextMisspelt(t.TypedDict):
    type: t.Literal["NextMisspelt"]
    value: t.Optional["FoundMisspelt"]


class Reply_Languages(t.TypedDict):
    type: t.Literal["Languages"]
    value: t.List["LanguageUse"]


class Reply_Squiggles(t.TypedDict):
    type: t.Literal["Squiggles"]
    value: t.List["Squiggle"]


class Reply_SlideSquiggles(t.TypedDict):
    type: t.Literal["SlideSquiggles"]
    value: t.List["SlideSquiggle"]


class Reply_Hello_Value(t.TypedDict):
    capabilities: t.List[str]
    decker: str
    protocol: int
    schema: str


class Reply_Hello(t.TypedDict):
    type: t.Literal["Hello"]
    value: "Reply_Hello_Value"


class Reply_Schema(t.TypedDict):
    type: t.Literal["Schema"]
    value: str


class Reply_Batch(t.TypedDict):
    type: t.Literal["Batch"]
    value: t.List["Reply"]


class Reply_Blocks_Value(t.TypedDict):
    blocks: t.List["Block"]
    revision: int


class Reply_Blocks(t.TypedDict):
    type: t.Literal["Blocks"]
    value: "Reply_Blocks_Value"


class Reply_Selection(t.TypedDict):
    type: t.Literal["Selection"]
    value: "Selection"


class Reply_Settled(t.TypedDict):
    type: t.Literal["Settled"]
    value: "Settled"


class Reply_Inserted(t.TypedDict):
    type: t.Literal["Inserted"]
    value: t.List["BlockId"]


class Reply_Png(t.TypedDict):
    type: t.Literal["Png"]
    value: str


class Reply_Measures(t.TypedDict):
    type: t.Literal["Measures"]
    value: "Measures"


class Reply_SlidesSelection(t.TypedDict):
    type: t.Literal["SlidesSelection"]
    value: "SlideSelection"


class Reply_MacroList(t.TypedDict):
    type: t.Literal["MacroList"]
    value: "MacroList"


class Reply_MacroInterpreter(t.TypedDict):
    type: t.Literal["MacroInterpreter"]
    value: "Interpreter"


class Reply_MacroPythons(t.TypedDict):
    type: t.Literal["MacroPythons"]
    value: "PythonList"


class Reply_MacroNeedsPython(t.TypedDict):
    type: t.Literal["MacroNeedsPython"]


class Reply_MacroNeedsConsent(t.TypedDict):
    type: t.Literal["MacroNeedsConsent"]
    value: "MacroConsent"


class Reply_Extensions(t.TypedDict):
    type: t.Literal["Extensions"]
    value: t.List["Extension"]


class Reply_MacroAnswers(t.TypedDict):
    type: t.Literal["MacroAnswers"]
    value: t.Optional[t.List["MacroAnswer"]]


class Reply_Diagnosis(t.TypedDict):
    type: t.Literal["Diagnosis"]
    value: "DiagnosisReply"


class Reply_Manager(t.TypedDict):
    type: t.Literal["Manager"]
    value: "ManagerReply"


class Reply_LayoutPage(t.TypedDict):
    type: t.Literal["LayoutPage"]
    value: t.Optional["PageView"]


class Reply_PdfTalk(t.TypedDict):
    type: t.Literal["PdfTalk"]
    value: "PdfTalk"


class Reply_PdfPage(t.TypedDict):
    type: t.Literal["PdfPage"]
    value: t.Optional["PageView"]


Reply = t.Union["Reply_Done", "Reply_Failed", "Reply_Opened", "Reply_Now", "Reply_LeftAt", "Reply_Outline", "Reply_PictureSays", "Reply_Block", "Reply_LabelHints", "Reply_LabelMarks", "Reply_LeftOut", "Reply_Whole", "Reply_Offers", "Reply_Summaries", "Reply_Source", "Reply_SourceView", "Reply_Found", "Reply_FoundInSlides", "Reply_FoundBoxes", "Reply_FoundOnSlides", "Reply_CopiedRich", "Reply_Formula", "Reply_Review", "Reply_NextChange", "Reply_Bases", "Reply_Fonts", "Reply_ComputerFonts", "Reply_Path", "Reply_FilesThere", "Reply_Versions", "Reply_NeedsKey", "Reply_SharedName", "Reply_Received", "Reply_Exported", "Reply_DrawingsNeedConsent", "Reply_FormulaSaid", "Reply_PdfCheck", "Reply_KindSamples", "Reply_FormSamples", "Reply_Editions", "Reply_Imported", "Reply_Merged", "Reply_SlidesModel", "Reply_SlideFields", "Reply_SlidesCopied", "Reply_SlidesPage", "Reply_SlidesLayers", "Reply_SlidesOverview", "Reply_Compared", "Reply_SlidesCompared", "Reply_LayoutPictures", "Reply_PictureSize", "Reply_SlidesBrought", "Reply_Questions", "Reply_PaperQuestions", "Reply_QuestionsBrought", "Reply_Followed", "Reply_BibEntries", "Reply_BibEntriesChanged", "Reply_KeyMade", "Reply_Library", "Reply_LibraryChanged", "Reply_NotationLibrary", "Reply_Notations", "Reply_NotationsChanged", "Reply_Values", "Reply_Drawn", "Reply_PreambleRead", "Reply_Suggestions", "Reply_NextMisspelt", "Reply_Languages", "Reply_Squiggles", "Reply_SlideSquiggles", "Reply_Hello", "Reply_Schema", "Reply_Batch", "Reply_Blocks", "Reply_Selection", "Reply_Settled", "Reply_Inserted", "Reply_Png", "Reply_Measures", "Reply_SlidesSelection", "Reply_MacroList", "Reply_MacroInterpreter", "Reply_MacroPythons", "Reply_MacroNeedsPython", "Reply_MacroNeedsConsent", "Reply_Extensions", "Reply_MacroAnswers", "Reply_Diagnosis", "Reply_Manager", "Reply_LayoutPage", "Reply_PdfTalk", "Reply_PdfPage"]


Reveal = t.TypedDict("Reveal", {"by": "RevealBy", "from": int})


class RevealBy_Paragraphs(t.TypedDict):
    type: t.Literal["Paragraphs"]


class RevealBy_Rows(t.TypedDict):
    type: t.Literal["Rows"]


class RevealBy_Columns(t.TypedDict):
    type: t.Literal["Columns"]


class RevealBy_Steps(t.TypedDict):
    type: t.Literal["Steps"]
    value: int


RevealBy = t.Union["RevealBy_Paragraphs", "RevealBy_Rows", "RevealBy_Columns", "RevealBy_Steps"]


class Review(t.TypedDict):
    changes: t.List["TrackedChange"]
    comments: t.List["PlacedComment"]
    differences: t.List["ShownDifference"]
    layouts: t.List["ProposedLayout"]
    tracking: bool


class ReviewCommand_Comment_Value(t.TypedDict):
    on: "CommentOn"
    words: str


class ReviewCommand_Comment(t.TypedDict):
    type: t.Literal["Comment"]
    value: "ReviewCommand_Comment_Value"


class ReviewCommand_Reply_Value(t.TypedDict):
    id: "CommentId"
    words: str


class ReviewCommand_Reply(t.TypedDict):
    type: t.Literal["Reply"]
    value: "ReviewCommand_Reply_Value"


class ReviewCommand_SetResolved_Value(t.TypedDict):
    id: "CommentId"
    resolved: bool


class ReviewCommand_SetResolved(t.TypedDict):
    type: t.Literal["SetResolved"]
    value: "ReviewCommand_SetResolved_Value"


class ReviewCommand_RemoveComment_Value(t.TypedDict):
    id: "CommentId"


class ReviewCommand_RemoveComment(t.TypedDict):
    type: t.Literal["RemoveComment"]
    value: "ReviewCommand_RemoveComment_Value"


class _ReviewCommand_Decide_Value_Optional(t.TypedDict, total=False):
    proposals: t.Optional[t.List[int]]


class ReviewCommand_Decide_Value(_ReviewCommand_Decide_Value_Optional):
    decision: "Decision"


class ReviewCommand_Decide(t.TypedDict):
    type: t.Literal["Decide"]
    value: "ReviewCommand_Decide_Value"


ReviewCommand = t.Union["ReviewCommand_Comment", "ReviewCommand_Reply", "ReviewCommand_SetResolved", "ReviewCommand_RemoveComment", "ReviewCommand_Decide"]


ReviewStatus = t.Literal["New", "Same", "Conflict", "CannotConvert"]


class Revision(t.TypedDict):
    author: str
    change: "Change"
    date: str


class RichCopy(t.TypedDict):
    html: str
    left: "NotCopied"
    source: str


Role = t.Literal["text", "background", "accent", "quiet", "color1", "color2", "color3", "color4", "color5"]


class Run(t.TypedDict):
    style: "CharStyle"
    text: str


class _Running_Optional(t.TypedDict, total=False):
    first_page_header: bool
    footer: "Heads"
    header: "Heads"
    header_italic: bool
    header_rule: bool
    left_header: "Heads"
    page_numbers: bool


class Running(_Running_Optional):
    pass


class SampleWords(t.TypedDict):
    heading: str
    points: t.List[str]
    subtitle: str
    title: str


class Scope_All(t.TypedDict):
    type: t.Literal["All"]


class Scope_Block(t.TypedDict):
    type: t.Literal["Block"]
    value: "BlockId"


class Scope_Span(t.TypedDict):
    type: t.Literal["Span"]
    value: "Span"


class Scope_Layout(t.TypedDict):
    type: t.Literal["Layout"]
    value: int


class Scope_Difference(t.TypedDict):
    type: t.Literal["Difference"]
    value: int


Scope = t.Union["Scope_All", "Scope_Block", "Scope_Span", "Scope_Layout", "Scope_Difference"]


Script = t.Literal["Normal", "Superscript", "Subscript"]


class Selection_Nothing(t.TypedDict):
    type: t.Literal["Nothing"]


class Selection_Text_Value(t.TypedDict):
    anchor: "Position"
    focus: "Position"


class Selection_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: "Selection_Text_Value"


class Selection_Block(t.TypedDict):
    type: t.Literal["Block"]
    value: "BlockId"


Selection = t.Union["Selection_Nothing", "Selection_Text", "Selection_Block"]


Separator = t.Literal["auto", "period", "colon", "en-dash", "em-dash", "space", "line-break"]


SessionId = int


class _Settings_Optional(t.TypedDict, total=False):
    pdf_slides: "SlidesPages"
    pdf_standard: str
    slide_numbers: "SlideNumbers"


class Settings(_Settings_Optional):
    citation_style: str
    preamble: str
    size: "Size"


class Settled(t.TypedDict):
    diagnostics: t.List["Diagnostic"]
    old_numbers: bool
    page_count: int
    revision: int


Severity = t.Literal["Error", "Warning", "Note"]


class Shape_Paragraph(t.TypedDict):
    type: t.Literal["Paragraph"]


class Shape_Heading(t.TypedDict):
    type: t.Literal["Heading"]
    value: int


class Shape_Item_Value(t.TypedDict):
    ordered: bool


class Shape_Item(t.TypedDict):
    type: t.Literal["Item"]
    value: "Shape_Item_Value"


class Shape_Quote(t.TypedDict):
    type: t.Literal["Quote"]


class Shape_Theorem(t.TypedDict):
    type: t.Literal["Theorem"]
    value: str


class Shape_Styled(t.TypedDict):
    type: t.Literal["Styled"]
    value: str


Shape = t.Union["Shape_Paragraph", "Shape_Heading", "Shape_Item", "Shape_Quote", "Shape_Theorem", "Shape_Styled"]


ShapeKind = t.Literal["Rectangle", "Ellipse", "Line", "Arrow", "Path"]


class _Sheets_Optional(t.TypedDict, total=False):
    lines: bool


class Sheets(_Sheets_Optional):
    per_page: int


class Showing_Slide_Value(t.TypedDict):
    click: int
    slide: "SlideId"


class Showing_Slide(t.TypedDict):
    type: t.Literal["Slide"]
    value: "Showing_Slide_Value"


class Showing_Page_Value(t.TypedDict):
    page: int
    part: "PagePart"


class Showing_Page(t.TypedDict):
    type: t.Literal["Page"]
    value: "Showing_Page_Value"


Showing = t.Union["Showing_Slide", "Showing_Page"]


class _Shown_Optional(t.TypedDict, total=False):
    atom: t.Optional["InlineKind"]
    caption_place: t.Optional["CaptionPlace"]
    caret: t.Optional["Caret"]
    chapter_file: t.Optional[str]
    heading: t.Optional["BlockId"]
    language: t.Optional[str]
    only: t.Optional[t.List[str]]
    section: t.Optional["Counts"]
    selected: t.Optional["Counts"]
    shape: t.Optional["Shape"]
    title_part: t.Optional["TitlePart"]


class Shown(_Shown_Optional):
    around: t.List[t.List[str]]
    boxes: t.List["Spot"]
    cells: t.List["CellPlace"]
    empty_caption: bool
    exercise_points: t.Dict[str, float]
    selection: "Selection"
    style: "CharStyle"


class _ShownDifference_Optional(t.TypedDict, total=False):
    ours: t.Optional[str]
    ours_read: t.Optional["Readable"]
    theirs_read: t.Optional["Readable"]


class ShownDifference(_ShownDifference_Optional):
    difference: "Difference"


class Signer(t.TypedDict):
    email: str
    name: str


class Size(t.TypedDict):
    height: float
    width: float


class Slide(t.TypedDict):
    attrs: "SlideAttrs"
    elements: t.List["Element"]
    id: "SlideId"
    notes: "Text"


class _SlideAttrs_Optional(t.TypedDict, total=False):
    background: t.Optional["Paint"]
    layout: t.Optional[str]
    only: t.List[str]
    section: t.Optional[str]
    subsection: t.Optional[str]
    unread: t.Dict[str, str]


class SlideAttrs(_SlideAttrs_Optional):
    name: str
    transition: "Transition"


class SlideChange_Name(t.TypedDict):
    type: t.Literal["Name"]
    value: str


class SlideChange_Section(t.TypedDict):
    type: t.Literal["Section"]
    value: t.Optional[str]


class SlideChange_Subsection(t.TypedDict):
    type: t.Literal["Subsection"]
    value: t.Optional[str]


class SlideChange_Background(t.TypedDict):
    type: t.Literal["Background"]
    value: t.Optional["Paint"]


class SlideChange_Transition(t.TypedDict):
    type: t.Literal["Transition"]
    value: "Transition"


class SlideChange_Only(t.TypedDict):
    type: t.Literal["Only"]
    value: t.List[str]


SlideChange = t.Union["SlideChange_Name", "SlideChange_Section", "SlideChange_Subsection", "SlideChange_Background", "SlideChange_Transition", "SlideChange_Only"]


class SlideCommand_Place(t.TypedDict):
    type: t.Literal["Place"]
    value: t.List[t.Tuple["ElementId", "Rect"]]


class SlideCommand_Rotate(t.TypedDict):
    type: t.Literal["Rotate"]
    value: float


class SlideCommand_Nudge(t.TypedDict):
    type: t.Literal["Nudge"]
    value: "Point"


class SlideCommand_Align(t.TypedDict):
    type: t.Literal["Align"]
    value: "Alignment"


class SlideCommand_Distribute(t.TypedDict):
    type: t.Literal["Distribute"]
    value: "Axis"


class SlideCommand_Flip(t.TypedDict):
    type: t.Literal["Flip"]
    value: "Axis"


class SlideCommand_AlignToSlide(t.TypedDict):
    type: t.Literal["AlignToSlide"]
    value: "Alignment"


class SlideCommand_DistributeOnSlide(t.TypedDict):
    type: t.Literal["DistributeOnSlide"]
    value: "Axis"


class SlideCommand_PasteStyle(t.TypedDict):
    type: t.Literal["PasteStyle"]
    value: "ElementId"


class SlideCommand_SetLocked(t.TypedDict):
    type: t.Literal["SetLocked"]
    value: bool


class SlideCommand_SetHidden(t.TypedDict):
    type: t.Literal["SetHidden"]
    value: bool


class SlideCommand_Reorder(t.TypedDict):
    type: t.Literal["Reorder"]
    value: "Order"


class SlideCommand_Group(t.TypedDict):
    type: t.Literal["Group"]


class SlideCommand_Ungroup(t.TypedDict):
    type: t.Literal["Ungroup"]


class _SlideCommand_InsertElement_Value_Optional(t.TypedDict, total=False):
    rect: t.Optional["Rect"]


class SlideCommand_InsertElement_Value(_SlideCommand_InsertElement_Value_Optional):
    what: "NewElement"


class SlideCommand_InsertElement(t.TypedDict):
    type: t.Literal["InsertElement"]
    value: "SlideCommand_InsertElement_Value"


class SlideCommand_AddField(t.TypedDict):
    type: t.Literal["AddField"]
    value: "Field"


class SlideCommand_ShareRepeated(t.TypedDict):
    type: t.Literal["ShareRepeated"]


class SlideCommand_ChangeElement(t.TypedDict):
    type: t.Literal["ChangeElement"]
    value: "ElementKind"


class SlideCommand_ChangeAttrs(t.TypedDict):
    type: t.Literal["ChangeAttrs"]
    value: "ElementAttrs"


class SlideCommand_Delete(t.TypedDict):
    type: t.Literal["Delete"]


class SlideCommand_Cut(t.TypedDict):
    type: t.Literal["Cut"]


class SlideCommand_Duplicate(t.TypedDict):
    type: t.Literal["Duplicate"]


class SlideCommand_Paste(t.TypedDict):
    type: t.Literal["Paste"]
    value: "Clipboard"


class SlideCommand_PastePlain(t.TypedDict):
    type: t.Literal["PastePlain"]
    value: str


class SlideCommand_PasteBlocks(t.TypedDict):
    type: t.Literal["PasteBlocks"]
    value: t.List["BlockKind"]


class SlideCommand_Insert(t.TypedDict):
    type: t.Literal["Insert"]
    value: "Text"


class SlideCommand_Split(t.TypedDict):
    type: t.Literal["Split"]


class SlideCommand_JoinBackward(t.TypedDict):
    type: t.Literal["JoinBackward"]


class SlideCommand_JoinForward(t.TypedDict):
    type: t.Literal["JoinForward"]


class SlideCommand_Restyle(t.TypedDict):
    type: t.Literal["Restyle"]
    value: "StyleChange"


class SlideCommand_FormatParagraphs(t.TypedDict):
    type: t.Literal["FormatParagraphs"]
    value: "ParagraphChange"


class SlideCommand_Indent_Value(t.TypedDict):
    deeper: bool


class SlideCommand_Indent(t.TypedDict):
    type: t.Literal["Indent"]
    value: "SlideCommand_Indent_Value"


class SlideCommand_InsertRow_Value(t.TypedDict):
    at: int


class SlideCommand_InsertRow(t.TypedDict):
    type: t.Literal["InsertRow"]
    value: "SlideCommand_InsertRow_Value"


class SlideCommand_InsertColumn_Value(t.TypedDict):
    at: int


class SlideCommand_InsertColumn(t.TypedDict):
    type: t.Literal["InsertColumn"]
    value: "SlideCommand_InsertColumn_Value"


class SlideCommand_RemoveRow_Value(t.TypedDict):
    row: int


class SlideCommand_RemoveRow(t.TypedDict):
    type: t.Literal["RemoveRow"]
    value: "SlideCommand_RemoveRow_Value"


class SlideCommand_RemoveColumn_Value(t.TypedDict):
    column: int


class SlideCommand_RemoveColumn(t.TypedDict):
    type: t.Literal["RemoveColumn"]
    value: "SlideCommand_RemoveColumn_Value"


class SlideCommand_MergeCells(t.TypedDict):
    type: t.Literal["MergeCells"]
    value: "Merge"


class SlideCommand_UnmergeCells_Value(t.TypedDict):
    column: int
    row: int


class SlideCommand_UnmergeCells(t.TypedDict):
    type: t.Literal["UnmergeCells"]
    value: "SlideCommand_UnmergeCells_Value"


class SlideCommand_SetColumn_Value(t.TypedDict):
    column: int
    to: "Column"


class SlideCommand_SetColumn(t.TypedDict):
    type: t.Literal["SetColumn"]
    value: "SlideCommand_SetColumn_Value"


class _SlideCommand_SetRowHeight_Value_Optional(t.TypedDict, total=False):
    share: t.Optional[float]


class SlideCommand_SetRowHeight_Value(_SlideCommand_SetRowHeight_Value_Optional):
    row: int


class SlideCommand_SetRowHeight(t.TypedDict):
    type: t.Literal["SetRowHeight"]
    value: "SlideCommand_SetRowHeight_Value"


class SlideCommand_SetHeaderRows(t.TypedDict):
    type: t.Literal["SetHeaderRows"]
    value: int


class _SlideCommand_FillCell_Value_Optional(t.TypedDict, total=False):
    color: t.Optional["Paint"]


class SlideCommand_FillCell_Value(_SlideCommand_FillCell_Value_Optional):
    column: int
    row: int


class SlideCommand_FillCell(t.TypedDict):
    type: t.Literal["FillCell"]
    value: "SlideCommand_FillCell_Value"


class SlideCommand_CropPicture_Value(t.TypedDict):
    crop: "Crop"
    natural: "Size"


class SlideCommand_CropPicture(t.TypedDict):
    type: t.Literal["CropPicture"]
    value: "SlideCommand_CropPicture_Value"


class SlideCommand_DrawPath_Value(t.TypedDict):
    closed: bool
    nodes: t.List["PathNode"]


class SlideCommand_DrawPath(t.TypedDict):
    type: t.Literal["DrawPath"]
    value: "SlideCommand_DrawPath_Value"


class SlideCommand_SetPath_Value(t.TypedDict):
    closed: bool
    nodes: t.List["PathNode"]


class SlideCommand_SetPath(t.TypedDict):
    type: t.Literal["SetPath"]
    value: "SlideCommand_SetPath_Value"


class SlideCommand_AppearNext(t.TypedDict):
    type: t.Literal["AppearNext"]


class SlideCommand_AddStep(t.TypedDict):
    type: t.Literal["AddStep"]
    value: "Step"


class SlideCommand_RemoveStep(t.TypedDict):
    type: t.Literal["RemoveStep"]
    value: int


SlideCommand_MoveStep_Value = t.TypedDict("SlideCommand_MoveStep_Value", {"from": int, "to": int})


class SlideCommand_MoveStep(t.TypedDict):
    type: t.Literal["MoveStep"]
    value: "SlideCommand_MoveStep_Value"


class SlideCommand_ChangeStep_Value(t.TypedDict):
    index: int
    step: "Step"


class SlideCommand_ChangeStep(t.TypedDict):
    type: t.Literal["ChangeStep"]
    value: "SlideCommand_ChangeStep_Value"


class SlideCommand_PlaceAt_Value(t.TypedDict):
    click: int
    rects: t.List[t.Tuple["ElementId", "Rect"]]


class SlideCommand_PlaceAt(t.TypedDict):
    type: t.Literal["PlaceAt"]
    value: "SlideCommand_PlaceAt_Value"


class SlideCommand_RotateAt_Value(t.TypedDict):
    click: int
    degrees: float


class SlideCommand_RotateAt(t.TypedDict):
    type: t.Literal["RotateAt"]
    value: "SlideCommand_RotateAt_Value"


class SlideCommand_SetReveal(t.TypedDict):
    type: t.Literal["SetReveal"]
    value: t.Optional["Reveal"]


class SlideCommand_SetRevealClicks(t.TypedDict):
    type: t.Literal["SetRevealClicks"]
    value: t.List[int]


class _SlideCommand_AddSlide_Value_Optional(t.TypedDict, total=False):
    layout: t.Optional[str]


class SlideCommand_AddSlide_Value(_SlideCommand_AddSlide_Value_Optional):
    pass


class SlideCommand_AddSlide(t.TypedDict):
    type: t.Literal["AddSlide"]
    value: "SlideCommand_AddSlide_Value"


class _SlideCommand_AddPresetSlide_Value_Optional(t.TypedDict, total=False):
    layout: t.Optional[str]


class SlideCommand_AddPresetSlide_Value(_SlideCommand_AddPresetSlide_Value_Optional):
    what: "NewSlide"


class SlideCommand_AddPresetSlide(t.TypedDict):
    type: t.Literal["AddPresetSlide"]
    value: "SlideCommand_AddPresetSlide_Value"


class SlideCommand_MoveSlides_Value(t.TypedDict):
    to: int


class SlideCommand_MoveSlides(t.TypedDict):
    type: t.Literal["MoveSlides"]
    value: "SlideCommand_MoveSlides_Value"


class SlideCommand_UseLayout(t.TypedDict):
    type: t.Literal["UseLayout"]
    value: t.Optional[str]


class SlideCommand_ChangeSlides(t.TypedDict):
    type: t.Literal["ChangeSlides"]
    value: "SlideChange"


class SlideCommand_SetNotes(t.TypedDict):
    type: t.Literal["SetNotes"]
    value: "Text"


SlideCommand_ReplaceFound_Value = t.TypedDict("SlideCommand_ReplaceFound_Value", {"span": "SlideSpan", "with": str})


class SlideCommand_ReplaceFound(t.TypedDict):
    type: t.Literal["ReplaceFound"]
    value: "SlideCommand_ReplaceFound_Value"


SlideCommand_ReplaceAll_Value = t.TypedDict("SlideCommand_ReplaceAll_Value", {"query": "Query", "with": str})


class SlideCommand_ReplaceAll(t.TypedDict):
    type: t.Literal["ReplaceAll"]
    value: "SlideCommand_ReplaceAll_Value"


SlideCommand_RenameNotation_Value = t.TypedDict("SlideCommand_RenameNotation_Value", {"from": str, "to": str})


class SlideCommand_RenameNotation(t.TypedDict):
    type: t.Literal["RenameNotation"]
    value: "SlideCommand_RenameNotation_Value"


class _SlideCommand_AddLayout_Value_Optional(t.TypedDict, total=False):
    theme: t.Optional[str]


class SlideCommand_AddLayout_Value(_SlideCommand_AddLayout_Value_Optional):
    name: str
    preset: "Preset"


class SlideCommand_AddLayout(t.TypedDict):
    type: t.Literal["AddLayout"]
    value: "SlideCommand_AddLayout_Value"


class SlideCommand_RemoveLayout(t.TypedDict):
    type: t.Literal["RemoveLayout"]
    value: str


class SlideCommand_RenameLayout_Value(t.TypedDict):
    new: str
    old: str


class SlideCommand_RenameLayout(t.TypedDict):
    type: t.Literal["RenameLayout"]
    value: "SlideCommand_RenameLayout_Value"


class SlideCommand_ChangeFields_Value(t.TypedDict):
    changes: t.List["FieldChange"]
    of: "Fielded"


class SlideCommand_ChangeFields(t.TypedDict):
    type: t.Literal["ChangeFields"]
    value: "SlideCommand_ChangeFields_Value"


class SlideCommand_AddTheme(t.TypedDict):
    type: t.Literal["AddTheme"]
    value: str


class SlideCommand_RemoveTheme(t.TypedDict):
    type: t.Literal["RemoveTheme"]
    value: str


class SlideCommand_RenameTheme_Value(t.TypedDict):
    new: str
    old: str


class SlideCommand_RenameTheme(t.TypedDict):
    type: t.Literal["RenameTheme"]
    value: "SlideCommand_RenameTheme_Value"


class SlideCommand_SetSettings(t.TypedDict):
    type: t.Literal["SetSettings"]
    value: "Settings"


class SlideCommand_ResizeSlides(t.TypedDict):
    type: t.Literal["ResizeSlides"]
    value: "Size"


class SlideCommand_SetMetadata(t.TypedDict):
    type: t.Literal["SetMetadata"]
    value: "Metadata"


SlideCommand_RenameTag_Value = t.TypedDict("SlideCommand_RenameTag_Value", {"from": str, "to": str})


class SlideCommand_RenameTag(t.TypedDict):
    type: t.Literal["RenameTag"]
    value: "SlideCommand_RenameTag_Value"


class SlideCommand_SetPictureInfo(t.TypedDict):
    type: t.Literal["SetPictureInfo"]
    value: "PictureChange"


class SlideCommand_ShowPictureCaption(t.TypedDict):
    type: t.Literal["ShowPictureCaption"]
    value: bool


class SlideCommand_Review(t.TypedDict):
    type: t.Literal["Review"]
    value: "ReviewCommand"


SlideCommand = t.Union["SlideCommand_Place", "SlideCommand_Rotate", "SlideCommand_Nudge", "SlideCommand_Align", "SlideCommand_Distribute", "SlideCommand_Flip", "SlideCommand_AlignToSlide", "SlideCommand_DistributeOnSlide", "SlideCommand_PasteStyle", "SlideCommand_SetLocked", "SlideCommand_SetHidden", "SlideCommand_Reorder", "SlideCommand_Group", "SlideCommand_Ungroup", "SlideCommand_InsertElement", "SlideCommand_AddField", "SlideCommand_ShareRepeated", "SlideCommand_ChangeElement", "SlideCommand_ChangeAttrs", "SlideCommand_Delete", "SlideCommand_Cut", "SlideCommand_Duplicate", "SlideCommand_Paste", "SlideCommand_PastePlain", "SlideCommand_PasteBlocks", "SlideCommand_Insert", "SlideCommand_Split", "SlideCommand_JoinBackward", "SlideCommand_JoinForward", "SlideCommand_Restyle", "SlideCommand_FormatParagraphs", "SlideCommand_Indent", "SlideCommand_InsertRow", "SlideCommand_InsertColumn", "SlideCommand_RemoveRow", "SlideCommand_RemoveColumn", "SlideCommand_MergeCells", "SlideCommand_UnmergeCells", "SlideCommand_SetColumn", "SlideCommand_SetRowHeight", "SlideCommand_SetHeaderRows", "SlideCommand_FillCell", "SlideCommand_CropPicture", "SlideCommand_DrawPath", "SlideCommand_SetPath", "SlideCommand_AppearNext", "SlideCommand_AddStep", "SlideCommand_RemoveStep", "SlideCommand_MoveStep", "SlideCommand_ChangeStep", "SlideCommand_PlaceAt", "SlideCommand_RotateAt", "SlideCommand_SetReveal", "SlideCommand_SetRevealClicks", "SlideCommand_AddSlide", "SlideCommand_AddPresetSlide", "SlideCommand_MoveSlides", "SlideCommand_UseLayout", "SlideCommand_ChangeSlides", "SlideCommand_SetNotes", "SlideCommand_ReplaceFound", "SlideCommand_ReplaceAll", "SlideCommand_RenameNotation", "SlideCommand_AddLayout", "SlideCommand_RemoveLayout", "SlideCommand_RenameLayout", "SlideCommand_ChangeFields", "SlideCommand_AddTheme", "SlideCommand_RemoveTheme", "SlideCommand_RenameTheme", "SlideCommand_SetSettings", "SlideCommand_ResizeSlides", "SlideCommand_SetMetadata", "SlideCommand_RenameTag", "SlideCommand_SetPictureInfo", "SlideCommand_ShowPictureCaption", "SlideCommand_Review"]


class SlideComment(t.TypedDict):
    comment: "Comment"
    on: "CommentOn"


class _SlideDelta_Optional(t.TypedDict, total=False):
    design: t.Optional["PageView"]
    misspelt: t.Optional["SlideMisspellings"]
    redo: t.Optional[str]
    undo: t.Optional[str]


class SlideDelta(_SlideDelta_Optional):
    diagnostics: t.List["Diagnostic"]
    modified: bool
    pages: t.List["SlidePage"]
    revision: int
    shown: "SlideShown"
    slides: t.List["SlideId"]


class _SlideDifference_Optional(t.TypedDict, total=False):
    after: t.Optional["ComparedSlide"]
    before: t.Optional["ComparedSlide"]


class SlideDifference(_SlideDifference_Optional):
    changed: bool
    moved: bool
    notes: bool


SlideId = int


class SlideInput_Key_Value(t.TypedDict):
    extend: bool
    key: "Key"
    word: bool


class SlideInput_Key(t.TypedDict):
    type: t.Literal["Key"]
    value: "SlideInput_Key_Value"


class SlideInput_Type(t.TypedDict):
    type: t.Literal["Type"]
    value: str


class SlideInput_Click_Value(t.TypedDict):
    count: int
    extend: bool
    x: float
    y: float


class SlideInput_Click(t.TypedDict):
    type: t.Literal["Click"]
    value: "SlideInput_Click_Value"


class SlideInput_Drag_Value(t.TypedDict):
    x: float
    y: float


class SlideInput_Drag(t.TypedDict):
    type: t.Literal["Drag"]
    value: "SlideInput_Drag_Value"


class SlideInput_SelectAll(t.TypedDict):
    type: t.Literal["SelectAll"]


class SlideInput_Put(t.TypedDict):
    type: t.Literal["Put"]
    value: "Text"


class SlideInput_Complete_Value(t.TypedDict):
    back: int
    offer: "Offer"


class SlideInput_Complete(t.TypedDict):
    type: t.Literal["Complete"]
    value: "SlideInput_Complete_Value"


class SlideInput_SetAtom(t.TypedDict):
    type: t.Literal["SetAtom"]
    value: "InlineKind"


SlideInput = t.Union["SlideInput_Key", "SlideInput_Type", "SlideInput_Click", "SlideInput_Drag", "SlideInput_SelectAll", "SlideInput_Put", "SlideInput_Complete", "SlideInput_SetAtom"]


class _SlideLayer_Optional(t.TypedDict, total=False):
    element: t.Optional["ElementId"]


class SlideLayer(_SlideLayer_Optional):
    margin: float
    pictures: t.List["LayerPicture"]


class SlideLayers(t.TypedDict):
    layers: t.List["SlideLayer"]
    slide: "SlideId"


class _SlideLayout_Optional(t.TypedDict, total=False):
    background: t.Optional["Paint"]
    theme: t.Optional[str]
    unread: t.Dict[str, str]


class SlideLayout(_SlideLayout_Optional):
    elements: t.List["Element"]
    hide_theme_elements: bool
    name: str
    placeholders: t.List["Placeholder"]
    style: "Style"


class SlideMisspellings(t.TypedDict):
    no_dictionary: t.List[str]
    slides: t.List["MisspeltSlide"]
    whole: bool


class SlideMisspelt(t.TypedDict):
    end: int
    site: "SlideSite"
    start: int


class _SlideNumber_Optional(t.TypedDict, total=False):
    handout: t.Optional[str]
    talk: t.Optional[str]


class SlideNumber(_SlideNumber_Optional):
    slide: "SlideId"
    title: str


SlideNumbers = t.Literal["talk", "each"]


class SlidePage(t.TypedDict):
    page: "PageView"
    slide: "SlideId"


class _SlideParagraph_Optional(t.TypedDict, total=False):
    align: t.Optional["Align"]
    bullet: t.Optional[int]
    click: t.Optional[int]
    font: t.Optional[str]
    line_spacing: t.Optional[float]
    mark: t.Optional[str]
    numbers: t.Optional[str]
    rtl: t.Optional[bool]
    size: t.Optional[float]
    space_after: t.Optional[float]
    space_before: t.Optional[float]
    start: t.Optional[int]
    unread: t.Dict[str, str]


class SlideParagraph(_SlideParagraph_Optional):
    text: "Text"


class SlidePart_Paragraph(t.TypedDict):
    type: t.Literal["Paragraph"]
    value: int


class SlidePart_Cell_Value(t.TypedDict):
    column: int
    row: int


class SlidePart_Cell(t.TypedDict):
    type: t.Literal["Cell"]
    value: "SlidePart_Cell_Value"


class SlidePart_Caption(t.TypedDict):
    type: t.Literal["Caption"]


SlidePart = t.Union["SlidePart_Paragraph", "SlidePart_Cell", "SlidePart_Caption"]


class SlidePosition(t.TypedDict):
    element: "ElementId"
    offset: int
    part: "SlidePart"


class SlideSelection_Nothing(t.TypedDict):
    type: t.Literal["Nothing"]


class SlideSelection_Slides(t.TypedDict):
    type: t.Literal["Slides"]
    value: t.List["SlideId"]


class SlideSelection_Elements_Value(t.TypedDict):
    container: "Container"
    elements: t.List["ElementId"]


class SlideSelection_Elements(t.TypedDict):
    type: t.Literal["Elements"]
    value: "SlideSelection_Elements_Value"


SlideSelection_Text_Value = t.TypedDict("SlideSelection_Text_Value", {"from": "SlidePosition", "to": "SlidePosition"})


class SlideSelection_Text(t.TypedDict):
    type: t.Literal["Text"]
    value: "SlideSelection_Text_Value"


SlideSelection = t.Union["SlideSelection_Nothing", "SlideSelection_Slides", "SlideSelection_Elements", "SlideSelection_Text"]


class _SlideShape_Optional(t.TypedDict, total=False):
    area: t.Optional["Rect"]
    fill: t.Optional["Paint"]
    stroke: t.Optional["Stroke"]


class SlideShape(_SlideShape_Optional):
    body: "TextBody"
    closed: bool
    flip: bool
    heads: "Arrowheads"
    kind: "ShapeKind"
    path: t.List["PathNode"]
    reverse: bool


class _SlideShown_Optional(t.TypedDict, total=False):
    slide: t.Optional["SlideId"]
    text: t.Optional["TextShown"]


class SlideShown(_SlideShown_Optional):
    frames: t.List["ElementFrame"]
    revision: int
    selection: "SlideSelection"


class SlideSite_Element_Value(t.TypedDict):
    element: "ElementId"
    part: "SlidePart"


class SlideSite_Element(t.TypedDict):
    type: t.Literal["Element"]
    value: "SlideSite_Element_Value"


class SlideSite_Notes_Value(t.TypedDict):
    slide: "SlideId"


class SlideSite_Notes(t.TypedDict):
    type: t.Literal["Notes"]
    value: "SlideSite_Notes_Value"


SlideSite = t.Union["SlideSite_Element", "SlideSite_Notes"]


class SlideSpan(t.TypedDict):
    end: int
    site: "SlideSite"
    slide: "SlideId"
    start: int


class SlideSquiggle(t.TypedDict):
    boxes: t.List["Spot"]
    end: int
    site: "SlideSite"
    slide: "SlideId"
    start: int


class SlidesCompared(t.TypedDict):
    changes: t.List["SlideDifference"]
    design: bool


class _SlidesModel_Optional(t.TypedDict, total=False):
    review: "SlidesReview"


class SlidesModel(_SlidesModel_Optional):
    layouts: t.List["SlideLayout"]
    meta: "Metadata"
    next_id: int
    settings: "Settings"
    shown: "SlidesShown"
    slides: t.List["Slide"]
    themes: t.List["Theme"]


class SlidesOverview(t.TypedDict):
    layouts: t.List[str]
    slides: t.List["OverviewSlide"]
    title: str


class SlidesPages2(t.TypedDict):
    Sheets: "Sheets"


SlidesPages = t.Union[t.Literal["Slides"], t.Literal["Clicks"], "SlidesPages2", t.Literal["Notes"]]


class SlidesReview(t.TypedDict):
    comments: t.List["SlideComment"]
    proposals: t.List["Proposal"]


class SlidesShown(t.TypedDict):
    editions: t.List["EditionSlides"]
    numbers: t.List["SlideNumber"]


class SourceFile(t.TypedDict):
    end: int
    file: str
    start: int


SourceForm = t.Literal["Decker", "Typst", "Latex"]


class _SourcePlace_Optional(t.TypedDict, total=False):
    block: t.Optional["BlockId"]
    element: t.Optional["ElementId"]
    slide: t.Optional["SlideId"]


class SourcePlace(_SourcePlace_Optional):
    end: int
    start: int


class SourceView(t.TypedDict):
    files: t.List["SourceFile"]
    places: t.List["SourcePlace"]
    text: str


class Span(t.TypedDict):
    block: "BlockId"
    end: int
    part: "Part"
    start: int


class SpellPlace_Document(t.TypedDict):
    type: t.Literal["Document"]
    value: "Position"


class SpellPlace_Slide_Value(t.TypedDict):
    offset: int
    site: "SlideSite"


class SpellPlace_Slide(t.TypedDict):
    type: t.Literal["Slide"]
    value: "SpellPlace_Slide_Value"


SpellPlace = t.Union["SpellPlace_Document", "SpellPlace_Slide"]


class Spelled(t.TypedDict):
    language: str
    latex: str
    typst: str


class Spot(t.TypedDict):
    bottom: float
    left: float
    page: int
    right: float
    top: float


class Squiggle(t.TypedDict):
    block: "BlockId"
    boxes: t.List["Spot"]
    end: int
    part: "Part"
    start: int


class _Step_Optional(t.TypedDict, total=False):
    unread: t.Dict[str, str]


class Step(_Step_Optional):
    at: int
    changes: "Changes"
    delay: float
    duration: float
    easing: "Easing"
    order: int
    trigger: "Trigger"


class _Stroke_Optional(t.TypedDict, total=False):
    dash: "Dash"


class Stroke(_Stroke_Optional):
    color: "Paint"
    width: float


class _Style_Optional(t.TypedDict, total=False):
    accent: t.Optional["Color"]
    color: t.Optional["Color"]
    font: t.Optional[str]
    quiet: t.Optional["Color"]
    size: t.Optional[float]


class Style(_Style_Optional):
    palette: t.List["Color"]


class StyleChange_Bold(t.TypedDict):
    type: t.Literal["Bold"]
    value: bool


class StyleChange_Italic(t.TypedDict):
    type: t.Literal["Italic"]
    value: bool


class StyleChange_Underline(t.TypedDict):
    type: t.Literal["Underline"]
    value: bool


class StyleChange_Strike(t.TypedDict):
    type: t.Literal["Strike"]
    value: bool


class StyleChange_SmallCaps(t.TypedDict):
    type: t.Literal["SmallCaps"]
    value: bool


class StyleChange_Code(t.TypedDict):
    type: t.Literal["Code"]
    value: bool


class StyleChange_Script(t.TypedDict):
    type: t.Literal["Script"]
    value: "Script"


class StyleChange_Color(t.TypedDict):
    type: t.Literal["Color"]
    value: t.Optional["Paint"]


class StyleChange_Highlight(t.TypedDict):
    type: t.Literal["Highlight"]
    value: t.Optional["Paint"]


class StyleChange_Named(t.TypedDict):
    type: t.Literal["Named"]
    value: t.Optional[str]


class StyleChange_Link(t.TypedDict):
    type: t.Literal["Link"]
    value: t.Optional[str]


class StyleChange_Language(t.TypedDict):
    type: t.Literal["Language"]
    value: t.Optional[str]


class StyleChange_Clear(t.TypedDict):
    type: t.Literal["Clear"]


class StyleChange_Toggle(t.TypedDict):
    type: t.Literal["Toggle"]
    value: "StyleChange"


StyleChange = t.Union["StyleChange_Bold", "StyleChange_Italic", "StyleChange_Underline", "StyleChange_Strike", "StyleChange_SmallCaps", "StyleChange_Code", "StyleChange_Script", "StyleChange_Color", "StyleChange_Highlight", "StyleChange_Named", "StyleChange_Link", "StyleChange_Language", "StyleChange_Clear", "StyleChange_Toggle"]


class Styled(t.TypedDict):
    style: str
    text: "Text"


class Suggestion(t.TypedDict):
    end: int
    language: str
    misspelt: bool
    start: int
    suggestions: t.List[str]
    word: str


class _SymbolList_Optional(t.TypedDict, total=False):
    size: t.Optional[float]


class SymbolList(_SymbolList_Optional):
    pass


class _Symbols_Optional(t.TypedDict, total=False):
    links: bool
    order: "ListOrder"
    title: str


class Symbols(_Symbols_Optional):
    pass


class _Table_Optional(t.TypedDict, total=False):
    revised_columns: t.List[int]
    revised_rows: t.List[int]


class Table(_Table_Optional):
    caption: "Text"
    columns: t.List["Column"]
    header_rows: int
    merges: t.List["Merge"]
    rows: t.List[t.List["Text"]]


class _TableBox_Optional(t.TypedDict, total=False):
    heights: t.List[float]
    rtl: bool
    size: t.Optional[float]
    stroke: t.Optional["Stroke"]


class TableBox(_TableBox_Optional):
    fills: t.List["CellFill"]
    table: "Table"


class _Tables_Optional(t.TypedDict, total=False):
    grid: bool


class Tables(_Tables_Optional):
    pass


class _TagSettings_Optional(t.TypedDict, total=False):
    letter: str
    unread: t.Dict[str, str]
    with_the_rest: bool


class TagSettings(_TagSettings_Optional):
    tag: str


Taking = t.Literal["New", "Joined", "Same"]


class TalkKey(t.TypedDict):
    alt: bool
    ctrl: bool
    key: str
    meta: bool
    released: bool
    repeat: bool
    shift: bool


class TemplateEntry(t.TypedDict):
    description: str
    id: str
    name: str
    translated: t.Dict[str, "InLanguage"]


Text = t.List["Inline"]


class _TextBody_Optional(t.TypedDict, total=False):
    align: t.Optional["VerticalAlign"]


class TextBody(_TextBody_Optional):
    no_wrap: bool
    not_bold: bool
    paragraphs: t.List["SlideParagraph"]
    shrink: bool


class _TextBox_Optional(t.TypedDict, total=False):
    fill: t.Optional["Paint"]
    placeholder: t.Optional[str]
    stroke: t.Optional["Stroke"]


class TextBox(_TextBox_Optional):
    body: "TextBody"


class _TextOptions_Optional(t.TypedDict, total=False):
    fallback: t.List[str]
    font: str
    hyphenate: bool
    indent: "Length"
    indent_first: "IndentFirst"
    justify: bool
    leading: float
    line_numbers: bool
    math_font: str
    paragraph_spacing: t.Union[float, t.Literal["auto"]]
    size: "Length"


class TextOptions(_TextOptions_Optional):
    pass


class _TextShown_Optional(t.TypedDict, total=False):
    atom: t.Optional["InlineKind"]
    caret: t.Optional["Caret"]


class TextShown(_TextShown_Optional):
    boxes: t.List["Spot"]
    element: "ElementId"
    style: "CharStyle"


class TextsHere(t.TypedDict):
    alt: str
    caption: "Text"


class _Theme_Optional(t.TypedDict, total=False):
    background: t.Optional["Paint"]
    unread: t.Dict[str, str]


class Theme(_Theme_Optional):
    elements: t.List["Element"]
    name: str
    placeholders: t.List["Placeholder"]
    style: "Style"


class _Theorem_Optional(t.TypedDict, total=False):
    undeclared: bool


class Theorem(_Theorem_Optional):
    kind: str
    name: str
    text: "Text"


class _TitleChange_Optional(t.TypedDict, total=False):
    after: t.Optional[str]
    before: t.Optional[str]


class TitleChange(_TitleChange_Optional):
    author: str
    name: str


TitlePart = t.Literal["Title", "Authors", "Summary", "Keywords"]


Tone = str


class TrackedChange(t.TypedDict):
    revision: "Revision"
    scope: "Scope"
    words: str


class Transition(t.TypedDict):
    duration: float
    effect: "Effect"


Trigger = t.Literal["With", "After"]


class TypstBox(t.TypedDict):
    source: str


class _Unfinished_Optional(t.TypedDict, total=False):
    report: t.Optional[str]


class Unfinished(_Unfinished_Optional):
    started: str


UseKind = t.Literal["Formula", "Acronym"]


class UsePlace_Document(t.TypedDict):
    type: t.Literal["Document"]
    value: "Position"


class UsePlace_Slides(t.TypedDict):
    type: t.Literal["Slides"]
    value: "SlideSelection"


UsePlace = t.Union["UsePlace_Document", "UsePlace_Slides"]


class _Value_Optional(t.TypedDict, total=False):
    compute: str
    description: str
    digits: t.Optional[int]
    unit: str


class Value(_Value_Optional):
    name: str
    value: "Amount"


class _ValueChange_Put_Value_Optional(t.TypedDict, total=False):
    old: t.Optional[str]


class ValueChange_Put_Value(_ValueChange_Put_Value_Optional):
    value: "Value"


class ValueChange_Put(t.TypedDict):
    type: t.Literal["Put"]
    value: "ValueChange_Put_Value"


class ValueChange_Remove_Value(t.TypedDict):
    name: str


class ValueChange_Remove(t.TypedDict):
    type: t.Literal["Remove"]
    value: "ValueChange_Remove_Value"


class ValueChange_NewVariant(t.TypedDict):
    type: t.Literal["NewVariant"]


ValueChange = t.Union["ValueChange_Put", "ValueChange_Remove", "ValueChange_NewVariant"]


class ValueRow(t.TypedDict):
    as_usual: bool
    formula: str
    uses: int
    value: "Value"


class ValuesView(t.TypedDict):
    file: str
    files: t.List[str]
    rows: t.List["ValueRow"]


class Version(t.TypedDict):
    author: str
    date: str
    id: "VersionId"
    note: str


VersionId = str


class _VersionList_Optional(t.TypedDict, total=False):
    elsewhere: t.Optional[str]
    shared: t.Optional[str]


class VersionList(_VersionList_Optional):
    agreed: bool
    changed: bool
    sent: bool
    versions: t.List["Version"]


VerticalAlign = t.Literal["Top", "Middle", "Bottom"]


class _Video_Optional(t.TypedDict, total=False):
    duration: t.Optional[float]
    poster: t.Optional[str]


class Video(_Video_Optional):
    looping: bool
    play: "Play"
    sound: bool
    source: str


class WindowLine(t.TypedDict):
    at: int
    level: "LineLevel"
    message: str
    module: str


class WindowRequest_Reveal(t.TypedDict):
    type: t.Literal["Reveal"]


class WindowRequest_Dock_Value(t.TypedDict):
    panel: str


class WindowRequest_Dock(t.TypedDict):
    type: t.Literal["Dock"]
    value: "WindowRequest_Dock_Value"


class WindowRequest_New_Value(t.TypedDict):
    panel: str


class WindowRequest_New(t.TypedDict):
    type: t.Literal["New"]
    value: "WindowRequest_New_Value"


class _WindowRequest_Presented_Value_Optional(t.TypedDict, total=False):
    slide: t.Optional["SlideId"]


class WindowRequest_Presented_Value(_WindowRequest_Presented_Value_Optional):
    pass


class WindowRequest_Presented(t.TypedDict):
    type: t.Literal["Presented"]
    value: "WindowRequest_Presented_Value"


class _WindowRequest_PresentsEdition_Value_Optional(t.TypedDict, total=False):
    edition: t.Optional[str]


class WindowRequest_PresentsEdition_Value(_WindowRequest_PresentsEdition_Value_Optional):
    pass


class WindowRequest_PresentsEdition(t.TypedDict):
    type: t.Literal["PresentsEdition"]
    value: "WindowRequest_PresentsEdition_Value"


class WindowRequest_TalkKey(t.TypedDict):
    type: t.Literal["TalkKey"]
    value: "TalkKey"


WindowRequest = t.Union["WindowRequest_Reveal", "WindowRequest_Dock", "WindowRequest_New", "WindowRequest_Presented", "WindowRequest_PresentsEdition", "WindowRequest_TalkKey"]


class Words(t.TypedDict):
    language: str
    text: str


class WrittenMetadata(t.TypedDict):
    anonymous: bool
    authors: t.List[str]
    date: "FileDate"
    keywords: t.List[str]
    subject: str
    title: str
