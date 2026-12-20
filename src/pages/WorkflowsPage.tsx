import { MacWorkflowDemos } from '../components/MacWorkflowDemos'

export default function WorkflowsPage() {
  return (
    <section className="mx-auto max-w-[960px] px-6 pt-10 pb-20">
      <div className="mb-10 text-center">
        <h1 className="font-editorial text-[40px] leading-[1.08] font-normal tracking-[-0.025em] text-[#141413] sm:text-[54px]">
          Watch Fi/o work <em className="italic text-[#1D4ED8]">inside your apps.</em>
        </h1>
        <p className="mx-auto mt-3 max-w-[500px] text-[15.5px] text-[#57534E]">
          Step through four real daily flows without ever switching tabs or opening Finder.
        </p>
      </div>

      <MacWorkflowDemos />
    </section>
  )
}
