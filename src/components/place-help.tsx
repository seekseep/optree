import { useState } from 'react'
import { CircleQuestionMarkIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'

/** 住民票のある場所をなぜ聞くのかを説明する「?」。label を渡すと言葉も並べる */
export function PlaceHelp({ label }: { label?: string }) {
  const [open, setOpen] = useState(false)
  const title = '住民票のある場所を入れる理由'
  return (
    <>
      <Button type="button" variant="ghost" size={label ? 'xs' : 'icon-xs'} className="text-muted-foreground" aria-label={label ? undefined : title} title={title} onClick={() => setOpen(true)}>
        <CircleQuestionMarkIcon className="size-4" />{label}
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            <DialogDescription>あなたの一票や意見が届くトピックを探すためです。</DialogDescription>
          </DialogHeader>
          <div className="grid gap-3 text-sm leading-6">
            <p>選挙の投票は、原則として住民票のある市区町村で行います。どこの市長や議員を選べるかも、この場所で決まります。</p>
            <p>入れておくと、その市区町村と都道府県、国でいま決まろうとしていることを、Claudeが探します。</p>
            <ul className="text-muted-foreground list-disc pl-5">
              <li>市区町村までで大丈夫です。番地はいりません。</li>
              <li>このPCに保存します。候補を選ぶときにClaudeに送り、GitHubのバックアップには送りません。</li>
              <li>引っ越して3か月たたないうちは、前の市区町村で投票することがあります。</li>
            </ul>
          </div>
          <DialogFooter><Button onClick={() => setOpen(false)}>閉じる</Button></DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
