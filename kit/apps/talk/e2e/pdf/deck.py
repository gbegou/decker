# How deck.pdf was made: a PowerPoint file written with python-pptx, then exported to PDF by
# LibreOffice (soffice --headless --convert-to pdf deck.pptx). A test of decker Talk presenting
# a PowerPoint export (pdf.test.mjs).

from pptx import Presentation
from pptx.util import Inches, Pt
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE
p=Presentation(); p.slide_width=Inches(13.333); p.slide_height=Inches(7.5)
s=p.slides.add_slide(p.slide_layouts[0]); s.shapes.title.text="Quarterly Review"; s.placeholders[1].text="Sales, growth and outlook — ünïcödé ✓"
s=p.slides.add_slide(p.slide_layouts[1]); s.shapes.title.text="Highlights"
tf=s.placeholders[1].text_frame; tf.text="Revenue up 12 %"
for t in ["Two new markets","Costs flat","Ligatures: office, fluffy, ﬁ"]:
    r=tf.add_paragraph(); r.text=t; r.level=1
s=p.slides.add_slide(p.slide_layouts[5]); s.shapes.title.text="Numbers"
cd=CategoryChartData(); cd.categories=["Q1","Q2","Q3","Q4"]; cd.add_series("2025",(10,12,9,14)); cd.add_series("2026",(11,15,13,18))
s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED, Inches(1),Inches(1.6),Inches(7),Inches(5), cd)
sh=s.shapes.add_shape(MSO_SHAPE.ROUNDED_RECTANGLE, Inches(8.5),Inches(2),Inches(4),Inches(3)); sh.fill.gradient(); sh.fill.gradient_angle=45
sh.text_frame.text="Gradient box"; 
for run in sh.text_frame.paragraphs[0].runs: run.font.size=Pt(28); run.font.bold=True
p.save("deck.pptx")
